//! ECB quotes are units per euro. Keep six decimal places and round only
//! the final invoice amount, including when switching between two non-EUR codes.
use chrono::NaiveDate;
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock, RwLock},
};

pub struct Rates {
    pub date: NaiveDate,
    quotes: BTreeMap<String, u64>,
}

const UNIT: u64 = 1_000_000;
const BUNDLED: &str = include_str!("../../assets/eurofxref.xml");
static LATEST: LazyLock<RwLock<Arc<Rates>>> = LazyLock::new(|| {
    let fallback = Rates::parse(BUNDLED).expect("verified ECB snapshot");
    RwLock::new(Arc::new(fallback))
});

impl Rates {
    pub fn current() -> Arc<Self> {
        LATEST.read().unwrap().clone()
    }

    fn parse(xml: &str) -> Option<Self> {
        // Only accept the fixed daily feed, never resolve XML entities.
        let attr = |s: &str, key: &str| {
            s.split_once(key)
                .and_then(|(_, v)| v.split_once('\''))
                .map(|(v, _)| v.to_owned())
        };
        let date = attr(xml, "<Cube time='")?.parse().ok()?;
        let mut quotes = BTreeMap::from([("EUR".into(), UNIT)]);
        for row in xml.split("<Cube currency='").skip(1) {
            let (code, rest) = row.split_once('\'')?;
            let rate = attr(rest.split_once("/>")?.0, "rate='")?;
            let (whole, fraction) = rate.split_once('.').unwrap_or((&rate, ""));
            if code.len() != 3
                || !code.bytes().all(|b| b.is_ascii_uppercase())
                || whole.is_empty()
                || whole.len() > 6
                || fraction.len() > 6
                || !whole
                    .bytes()
                    .chain(fraction.bytes())
                    .all(|b| b.is_ascii_digit())
            {
                return None;
            }
            let value = whole.parse::<u64>().ok()? * UNIT
                + format!("{fraction:0<6}").parse::<u64>().ok()?;
            if value == 0 || quotes.insert(code.into(), value).is_some() {
                return None;
            }
        }
        (quotes.contains_key("USD")
            && quotes.contains_key("IDR")
            && xml.contains("</gesmes:Envelope>"))
        .then_some(Self { date, quotes })
    }

    pub fn codes(&self) -> impl Iterator<Item = &str> {
        self.quotes.keys().map(String::as_str)
    }

    pub fn convert(&self, cents: u64, from: &str, to: &str) -> Option<u64> {
        if from.trim().eq_ignore_ascii_case(to.trim()) || cents == 0 {
            return Some(cents);
        }
        let quote = |code: &str| {
            self.quotes
                .get(&code.trim().to_ascii_uppercase())
                .map(|v| u128::from(*v))
        };
        let base = quote(from)?;
        let result = (u128::from(cents) * quote(to)? + base / 2) / base;
        (result < 100_000_000_000_000).then_some(result as u64)
    }

    #[cfg(windows)]
    pub fn refresh() {
        use std::sync::Mutex;
        static CHECKED: Mutex<Option<NaiveDate>> = Mutex::new(None);
        let today = chrono::Utc::now().date_naive();
        if CHECKED.lock().unwrap().replace(today) == Some(today) {
            return;
        }
        std::thread::spawn(move || {
            let Ok(xml) = crate::native::exchange_rates() else {
                return;
            };
            if let Some(next) = Self::parse(&xml)
                && next.date <= today
                && next.date > Self::current().date
                && next.quotes.len() >= Self::current().quotes.len()
            {
                *LATEST.write().unwrap() = Arc::new(next);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    #[ignore = "requires network access to the ECB daily feed"]
    fn live_reference_rates() {
        let xml = crate::native::exchange_rates().unwrap();
        let rates = Rates::parse(&xml).unwrap();
        assert!(rates.convert(2000, "USD", "IDR").is_some());
        println!("ECB reference date {}", rates.date);
    }
    #[test]
    fn cross_rates_round_once_and_validate_input() {
        let r = Rates::parse(BUNDLED).unwrap();
        for code in [
            "USD", "EUR", "IDR", "GBP", "CAD", "JPY", "INR", "MYR", "SGD", "AUD",
        ] {
            assert!(r.convert(2000, "USD", code).is_some());
        }
        assert_eq!(r.convert(100, "eur", "USD"), Some(107));
        assert_eq!(r.convert(100, "EUR", "IDR"), Some(1967973));
        assert_eq!(r.convert(100, "USD", "XYZ"), None);
        assert_eq!(r.convert(99_999_999_999_999, "USD", "IDR"), None);
        assert!(Rates::parse(&BUNDLED.replace("1.0707", "0")).is_none());
        assert!(Rates::parse("<html/>").is_none());
    }
}
