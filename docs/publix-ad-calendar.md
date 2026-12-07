# Publix ad calendar (ad break day)

Reference note for this project. Verified against the live feeds on
2026-12-07/08; re-verify with the one-request check at the bottom whenever the
ad dates look wrong.

## The rule

Publix runs **two ad calendars at the same time**, split by store:

| `weeklyAd.breakDay` | Ad starts | Ad ends | Stores (2026-12 sample) |
| --- | --- | --- | --- |
| `5` | **Thursday** | Wednesday | 438 stores, all in Florida on Eastern time |
| `4` | **Wednesday** | Tuesday | everywhere else: FL Panhandle (CST), GA, AL, SC, NC, TN, VA, KY |

Week of 2026-12-07 as returned by the feed:

- breakDay 5 → `12/3 – 12/9`
- breakDay 4 → `12/2 – 12/8`

The split is a time-zone split, not a state split: Pensacola and the rest of the
CST Panhandle are in Florida but use the Wednesday calendar like Alabama and
Georgia.

There is no per-store variation inside a zone — every store in a zone reports
the same break day and the same ad dates.

## Where it comes from

The store locator already carries it, so no ad payload is needed:

```
GET https://services.publix.com/storelocator/api/v1/stores?zip=32801&radius=25
accept: application/json
referer: https://www.publix.com/

stores[].storeNumber
stores[].timeZoneName          "EST" | "CST"
stores[].weeklyAd.breakDay     "5" (Thu) | "4" (Wed)
stores[].weeklyAd.storeId      internal id, not needed
```

Corroborate with the ad feed itself — every item carries the week's bounds:

```
GET https://services.publix.com/api/v4/savings?...&getSavingType=weeklyAd
header: publixstore: <storeNumber>

Savings[].wa_startDate             ISO, e.g. 2026-12-03T00:00:00Z
Savings[].wa_startDateFormatted    "12/3"
Savings[].wa_endDateFormatted      "12/9"
```

`wa_startDateFormatted` is unambiguous for the local calendar day; the ISO field
is stored as UTC midnight of that same day, so don't convert it with a local
timezone before reading the weekday.

## Using it

```ts
// 4 = Wednesday, 5 = Thursday (day-of-week ids as Publix reports them)
const AD_START_WEEKDAY = { 4: 'Wed', 5: 'Thu' } as const;
```

- Schedule background checks for the morning of the store's break day, not for a
  fixed weekday in the app. A store with breakDay 5 has no new ad on Wednesday.
- When showing an ad week, use `wa_startDateFormatted` / `wa_endDateFormatted`
  from the feed rather than computing dates.
- To place a store in a zone without downloading its ad, read `breakDay` plus
  `timeZoneName`; both come back from the same locator call used for store search.

## One-request check

Pick a Wednesday/Thursday and compare one store per zone:

```pwsh
$h = @{ accept = 'application/json'; referer = 'https://www.publix.com/' }
# 886 = Orlando (breakDay 5), 1522 = Pensacola (breakDay 4)
'886','1522' | % {
  $j = Invoke-RestMethod "https://services.publix.com/api/v4/savings?pageSize=0&getSavingType=weeklyAd&languageID=1" -Headers ($h + @{ publixstore = $_ })
  $i = $j.Savings | ? { $_.wa_promotionType -eq 'Weekly Ad' } | select -First 1
  "$_ start=$($i.wa_startDateFormatted) end=$($i.wa_endDateFormatted)"
}
```

## Caveats

- `breakDay` is a raw day-of-week integer. 4 = Wednesday and 5 = Thursday was
  established empirically (438 stores at 5 start Thursday), not from documentation.
- Store records `9997` and `9999` (Lakeland) have no `weeklyAd` object at all;
  skip any store without one.
- The locator returns at most 35 stores per query and ignores pagination
  parameters, so a full census needs a grid of ZIP or city queries.
- Both feeds are unofficial and can change without notice.
- 2026-12 is a two-calendar week; third-party ad pages list it the same way
  ("3/25–4/4 or 3/26–4/4"), which is a useful external cross-check.
- One week of data. Re-run the check after any Publix ad-schedule change; the
  zone table above should be treated as verified for December 2026.
