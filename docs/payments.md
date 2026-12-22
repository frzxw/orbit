# Match payments to renewals

A trusted local billing automation can replace `payments.json` in the same folder as `subscriptions.json`. On Windows this is `%LOCALAPPDATA%\Orbit`. Orbit checks the file about once a minute. Use a JSON array of current payment records up to 2 MB. For example, this payment covers January, with the next renewal due on February 1.

```json
[{"provider":"Claude","email":"alex@example.com","plan":"Pro","currency":"USD","cents":2000,"status":"paid","paid_on":"2027-01-01","period_start":"2027-01-01","period_end":"2027-02-01"}]
```

The end date is exclusive. The account, saved plan, price, currency and dates must match the active subscription. Set the plan and billing dates in Orbit first. Replace refunded entries or remove them. Only a current matching record can display **Paid**. Other statuses do not prove nonpayment.

Orbit trusts this local file. It cannot verify the issuer or read a bank, inbox, PDF or billing portal. An external exporter is required for unattended updates. Keep this file private and remove it with other local data when you no longer need it.
