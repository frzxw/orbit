//! Windows has a pointing hand but no open or closed grab hand.
//! Build the two monochrome cursors once at the user's cursor size.
use super::*;

const OPEN: &[&str] = &[
    "         ##",
    "        #..# ##",
    "    ##  #..##..#",
    "   #..# #..##..#",
    "   #..# #..##..#  ##",
    "   #...##..##..# #..#",
    "    #..##..##..##...#",
    "    #..##..##..##..#",
    "    #...#..#...#...#",
    " ## #.............#",
    "#..##.............#",
    "#...#.............#",
    " #................#",
    "  #...............#",
    "   #.............#",
    "    #............#",
    "     #..........#",
    "      #........#",
    "      #........#",
    "      ##########",
];
const CLOSED: &[&str] = &[
    "       ###",
    "    ###...####",
    "   #...#..#...###",
    "   #...#..#..#...#",
    "   #...#..#..#...#",
    " ###...#.....#...#",
    "#...#............#",
    "#....#...........#",
    " #...............#",
    "  #.............#",
    "   #............#",
    "    #..........#",
    "     #........#",
    "     #........#",
    "     ##########",
];

pub struct Grab([HCURSOR; 2]);

impl Grab {
    pub fn new() -> Self {
        Self([cursor(OPEN), cursor(CLOSED)])
    }

    pub fn show(&self, pressed: bool) {
        let handle = self.0[usize::from(pressed)];
        // SAFETY: custom handles remain owned until the window loop ends.
        unsafe {
            SetCursor(if handle.is_null() {
                LoadCursorW(null_mut(), IDC_HAND)
            } else {
                handle
            });
        }
    }
}

fn cursor(rows: &[&str]) -> HCURSOR {
    // SAFETY: both bit planes have word-aligned rows for the requested size.
    unsafe {
        let size = GetSystemMetrics(SM_CXCURSOR).clamp(16, 256) as usize;
        let stride = size.div_ceil(16) * 2;
        let mut and = vec![0xff_u8; stride * size];
        let mut xor = vec![0_u8; stride * size];
        let left = (32 - rows.iter().map(|r| r.len()).max().unwrap_or(0)) / 2;
        let top = (32 - rows.len()) / 2;
        for y in 0..size {
            let Some(row) = rows.get((y * 32 / size).wrapping_sub(top)) else {
                continue;
            };
            for x in 0..size {
                let pixel = row.as_bytes().get((x * 32 / size).wrapping_sub(left));
                let i = y * stride + x / 8;
                let bit = 0x80 >> (x % 8);
                if matches!(pixel, Some(b'#' | b'.')) {
                    and[i] &= !bit;
                    if pixel == Some(&b'.') {
                        xor[i] |= bit;
                    }
                }
            }
        }
        let n = size as i32;
        CreateCursor(
            GetModuleHandleW(null()),
            n / 2,
            n / 2,
            n,
            n,
            and.as_ptr().cast(),
            xor.as_ptr().cast(),
        )
    }
}

impl Drop for Grab {
    fn drop(&mut self) {
        for handle in self.0 {
            if !handle.is_null() {
                // SAFETY: these handles were created by CreateCursor, never shared.
                unsafe {
                    DestroyCursor(handle);
                }
            }
        }
    }
}
