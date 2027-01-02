//! The calendars AOO's `CalendarWrapper` offers. The Gregorian one is ICU's: a proleptic Julian
//! calendar before 15 October 1582 and the Gregorian one from then on, with weeks numbered by
//! the calendar's first day of the week and minimal days in the first week. The others map the
//! Gregorian fields as i18npool's calendar classes do: era tables for the Japanese, Taiwanese
//! and Thai Buddhist calendars, and their own arithmetic for the Hijri and Jewish ones.

/// Julian day number of 15 October 1582, the first Gregorian day.
pub const GREGORIAN_CUTOVER_JDN: i64 = 2_299_161;
/// Julian day number of 30 December 1899, Calc's default null date.
pub const NULL_DATE_JDN: i64 = 2_415_019;

/// A calendar date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    /// Astronomical year: 0 is 1 BC.
    pub year: i64,
    /// 1 to 12.
    pub month: u32,
    /// 1 to 31.
    pub day: u32,
}

impl Date {
    /// The era index (0 = BC, 1 = AD) and the year within the era.
    pub fn era_year(&self) -> (usize, i64) {
        if self.year <= 0 {
            (0, 1 - self.year)
        } else {
            (1, self.year)
        }
    }
}

fn from_jdn_julian(j: i64) -> Date {
    let c = j + 32082;
    let d = (4 * c + 3).div_euclid(1461);
    let e = c - (1461 * d).div_euclid(4);
    let m = (5 * e + 2).div_euclid(153);
    Date {
        year: d - 4800 + m / 10,
        month: (m + 3 - 12 * (m / 10)) as u32,
        day: (e - (153 * m + 2).div_euclid(5) + 1) as u32,
    }
}

fn from_jdn_gregorian(j: i64) -> Date {
    let a = j + 32044;
    let b = (4 * a + 3).div_euclid(146_097);
    let c = a - (146_097 * b).div_euclid(4);
    let d = (4 * c + 3).div_euclid(1461);
    let e = c - (1461 * d).div_euclid(4);
    let m = (5 * e + 2).div_euclid(153);
    Date {
        year: 100 * b + d - 4800 + m / 10,
        month: (m + 3 - 12 * (m / 10)) as u32,
        day: (e - (153 * m + 2).div_euclid(5) + 1) as u32,
    }
}

/// The date of a Julian day number.
pub fn date_from_jdn(j: i64) -> Date {
    if j >= GREGORIAN_CUTOVER_JDN {
        from_jdn_gregorian(j)
    } else {
        from_jdn_julian(j)
    }
}

fn jdn_gregorian(year: i64, month: u32, day: u32) -> i64 {
    let a = (14 - i64::from(month)) / 12;
    let y = year + 4800 - a;
    let m = i64::from(month) + 12 * a - 3;
    i64::from(day) + (153 * m + 2) / 5 + 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400)
        - 32045
}

fn jdn_julian(year: i64, month: u32, day: u32) -> i64 {
    let a = (14 - i64::from(month)) / 12;
    let y = year + 4800 - a;
    let m = i64::from(month) + 12 * a - 3;
    i64::from(day) + (153 * m + 2) / 5 + 365 * y + y.div_euclid(4) - 32083
}

/// The Julian day number of a date, Julian before the cutover and Gregorian from it.
pub fn jdn(year: i64, month: u32, day: u32) -> i64 {
    let g = jdn_gregorian(year, month, day);
    if g >= GREGORIAN_CUTOVER_JDN {
        g
    } else {
        jdn_julian(year, month, day)
    }
}

/// Whether `year` is a leap year in the calendar in force that year.
pub fn is_leap_year(year: i64) -> bool {
    if year > 1582 {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    } else {
        year.rem_euclid(4) == 0
    }
}

/// Days in a month of a year.
pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
    }
}

/// Day of the week of a Julian day number, 0 = Sunday.
pub fn weekday(j: i64) -> u32 {
    (j + 1).rem_euclid(7) as u32
}

fn year_length(year: i64) -> i64 {
    jdn(year + 1, 1, 1) - jdn(year, 1, 1)
}

/// ICU's `Calendar::weekNumber`.
fn week_number(desired_day: i64, day_of_week: i64, first_dow: i64, minimal: i64) -> i64 {
    let mut start = (day_of_week - first_dow - desired_day + 1) % 7;
    if start < 0 {
        start += 7;
    }
    let mut week = (desired_day + start - 1) / 7;
    if 7 - start >= minimal {
        week += 1;
    }
    week
}

/// Week of the year of a Julian day number, as ICU's `GregorianCalendar` numbers it.
/// `first_dow` is 0 for Sunday; `minimal` is the minimal days in the first week.
pub fn week_of_year(j: i64, first_dow: u32, minimal: u32) -> u32 {
    let date = date_from_jdn(j);
    let doy = j - jdn(date.year, 1, 1) + 1;
    let dow = i64::from(weekday(j)) + 1; // 1 = Sunday, as in ICU
    let first = i64::from(first_dow) + 1;
    let minimal = i64::from(minimal.clamp(1, 7));
    let rel_dow = (dow + 7 - first) % 7;
    let rel_dow_jan1 = (dow - doy + 7001 - first) % 7;
    let mut woy = (doy - 1 + rel_dow_jan1) / 7;
    if 7 - rel_dow_jan1 >= minimal {
        woy += 1;
    }
    let ylen = year_length(date.year);
    if woy == 0 {
        let prev_doy = doy + year_length(date.year - 1);
        woy = week_number(prev_doy, dow, first, minimal);
    } else if doy >= ylen - 5 {
        let mut last_rel_dow = (rel_dow + ylen - doy) % 7;
        if last_rel_dow < 0 {
            last_rel_dow += 7;
        }
        if 6 - last_rel_dow >= minimal && doy + 7 - rel_dow > ylen {
            woy = 1;
        }
    }
    woy as u32
}

/// The day index (0 = Sunday) of a locale's `start_day_of_week` id.
pub fn day_index(id: &str) -> u32 {
    match id {
        "mon" => 1,
        "tue" => 2,
        "wed" => 3,
        "thu" => 4,
        "fri" => 5,
        "sat" => 6,
        _ => 0,
    }
}

/// The calendar fields `Calendar_gregorian::getValue` hands out, after the calendar's
/// `mapFromGregorian`: all `sal_Int16`, as in AOO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fields {
    pub era: i16,
    /// Year within the era.
    pub year: i16,
    /// 0-based month.
    pub month: i16,
    pub day: i16,
    /// 0 = Sunday.
    pub weekday: i16,
    pub week_of_year: i16,
}

/// An era start of the calendars `Calendar_gregorian` derives with an era table.
struct Era {
    year: i16,
    month: i16,
    day: i16,
}

const GENGOU_ERAS: &[Era] = &[
    Era {
        year: 1868,
        month: 1,
        day: 1,
    },
    Era {
        year: 1912,
        month: 7,
        day: 30,
    },
    Era {
        year: 1926,
        month: 12,
        day: 25,
    },
    Era {
        year: 1989,
        month: 1,
        day: 8,
    },
    Era {
        year: 2019,
        month: 5,
        day: 1,
    },
];
const ROC_ERAS: &[Era] = &[Era {
    year: 1912,
    month: 1,
    day: 1,
}];
const BUDDHIST_ERAS: &[Era] = &[Era {
    year: -542,
    month: 1,
    day: 1,
}];

fn era_table(id: &str) -> Option<&'static [Era]> {
    match id {
        "gengou" => Some(GENGOU_ERAS),
        "ROC" => Some(ROC_ERAS),
        "buddhist" => Some(BUDDHIST_ERAS),
        _ => None,
    }
}

/// Whether the calendar maps years through an era table (`eraArray`): Japanese, Taiwanese
/// and Thai Buddhist.
pub fn has_era_table(id: &str) -> bool {
    era_table(id).is_some()
}

/// The fields of Julian day `j` in the calendar `id` (a locale calendar's `unoid`), with weeks
/// counted from `first_dow` (0 = Sunday) and `minimal` days in the first week.
pub fn fields(id: &str, j: i64, first_dow: u32, minimal: u32) -> Fields {
    let date = date_from_jdn(j);
    let (era, year) = date.era_year();
    let mut f = Fields {
        era: era as i16,
        year: year as i16,
        month: date.month as i16 - 1,
        day: date.day as i16,
        weekday: weekday(j) as i16,
        week_of_year: week_of_year(j, first_dow, minimal) as i16,
    };
    match id {
        "hijri" => hijri_from_gregorian(&mut f),
        "jewish" => jewish_from_gregorian(&mut f),
        _ => {
            if let Some(eras) = era_table(id) {
                eras_from_gregorian(&mut f, eras);
            }
        }
    }
    f
}

/// `Calendar_gregorian::mapFromGregorian` with an era table.
fn eras_from_gregorian(f: &mut Fields, eras: &[Era]) {
    let (m, d) = (f.month + 1, f.day);
    let mut y = f.year;
    if f.era == 0 {
        y = 1i16.wrapping_sub(y);
    }
    let mut e = 0;
    while e < eras.len() {
        let a = &eras[e];
        let before = if y != a.year {
            y < a.year
        } else if m != a.month {
            m < a.month
        } else {
            d < a.day
        };
        if before {
            break;
        }
        e += 1;
    }
    f.era = e as i16;
    f.year = if e == 0 {
        eras[0].year.wrapping_sub(y)
    } else {
        y.wrapping_sub(eras[e - 1].year).wrapping_add(1)
    };
}

// Calendar_hijri.
// AOO writes 0.01745329251994329577; an f64 keeps what it can.
const RAD_PER_DEG: f64 = 0.017_453_292_519_943_295;
const SYN_PERIOD: f64 = 29.530_588_68;
const JD1900: f64 = 2_415_020.759_33;
const SYN_REF: i32 = 1252;
const GREG_REF: i32 = 1422;

fn new_moon(n: i32) -> f64 {
    let k = f64::from(n);
    let t = k / 1236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let mut jd = JD1900 + SYN_PERIOD * k - 0.000_117_8 * t2 - 0.000_000_155 * t3
        + 0.000_33 * (RAD_PER_DEG * (166.56 + 132.87 * t - 0.009_173 * t2)).sin();
    let sa = RAD_PER_DEG * (359.2242 + 29.105_356_08 * k - 0.000_033_3 * t2 - 0.000_003_47 * t3);
    let ma = RAD_PER_DEG * (306.0253 + 385.816_918_06 * k + 0.010_730_6 * t2 + 0.000_012_36 * t3);
    let tf = RAD_PER_DEG * 2.0 * (21.2964 + 390.670_506_46 * k - 0.001_652_8 * t2 - 0.000_002_39 * t3);
    let xtra = (0.1734 - 0.000_393 * t) * sa.sin() + 0.0021 * (sa * 2.0).sin() - 0.4068 * ma.sin()
        + 0.0161 * (2.0 * ma).sin()
        - 0.0004 * (3.0 * ma).sin()
        + 0.0104 * tf.sin()
        - 0.0051 * (sa + ma).sin()
        - 0.0074 * (sa - ma).sin()
        + 0.0004 * (tf + sa).sin()
        - 0.0004 * (tf - sa).sin()
        - 0.0006 * (tf + ma).sin()
        + 0.0010 * (tf - ma).sin()
        + 0.0005 * (sa + 2.0 * ma).sin();
    jd += xtra - (0.41 + 1.2053 * t + 0.4992 * t2) / 1440.0;
    jd
}

/// `Calendar_hijri::getJulianDay`.
fn hijri_julian_day(day: i32, month: i32, year: i32) -> f64 {
    if year == 0 {
        return -1.0;
    }
    if year == 1582 && month == 10 && day > 4 && day < 15 {
        return -1.0;
    }
    let (jy, jm) = if month > 2 {
        (f64::from(year), f64::from(month + 1))
    } else {
        (f64::from(year - 1), f64::from(month + 13))
    };
    let mut intgr = ((365.25 * jy) as i32)
        .wrapping_add((30.6001 * jm) as i32)
        .wrapping_add(day)
        .wrapping_add(1_720_995);
    let gregcal = f64::from(15 + 31 * (10 + 12 * 1582));
    if f64::from(day + 31 * (month + 12 * year)) >= gregcal {
        let ja = f64::from((0.01 * jy) as i32);
        intgr = intgr.wrapping_add((2.0 - ja + f64::from((0.25 * ja) as i32)) as i32);
    }
    f64::from(intgr)
}

/// `Calendar_hijri::mapFromGregorian` and `getHijri`.
fn hijri_from_gregorian(f: &mut Fields) {
    let mut year = i32::from(f.year);
    if f.era == 0 {
        year = -year;
    }
    let julday = hijri_julian_day(i32::from(f.day), i32::from(f.month) + 1, year);
    let synmonth = (0.5 + (julday - JD1900) / SYN_PERIOD) as i32;
    let mut newsyn = synmonth;
    let prevday = f64::from(julday as i32) - 0.5;
    let mut newjd;
    loop {
        newjd = new_moon(newsyn);
        newsyn -= 1;
        if newjd <= prevday {
            break;
        }
    }
    newsyn += 1;
    let syndiff = newsyn - SYN_REF;
    let day = (f64::from(julday as i32) - newjd + 0.5) as i32;
    let mut month = syndiff % 12 + 1;
    let mut year = GREG_REF + syndiff / 12;
    if syndiff != 0 && month <= 0 {
        month += 12;
        year -= 1;
    }
    if year <= 0 {
        year -= 1;
    }
    f.day = day as i16;
    f.month = (month - 1) as i16;
    f.year = year.abs() as i16;
    f.era = if (year as i16) < 1 { 0 } else { 1 };
}

// Calendar_jewish, from Reingold and Dershowitz.
const HEBREW_EPOCH: i32 = -1_373_429;

fn hebrew_leap_year(year: i32) -> bool {
    (7i32.wrapping_mul(year).wrapping_add(1)) % 19 < 7
}

fn last_month_of_hebrew_year(year: i32) -> i32 {
    if hebrew_leap_year(year) { 13 } else { 12 }
}

fn hebrew_elapsed_days(year: i32) -> i32 {
    let y = year.wrapping_sub(1);
    let months = 235i32
        .wrapping_mul(y / 19)
        .wrapping_add(12i32.wrapping_mul(y % 19))
        .wrapping_add((7i32.wrapping_mul(y % 19) + 1) / 19);
    let parts = 204i32.wrapping_add(793i32.wrapping_mul(months % 1080));
    let hours = 5i32
        .wrapping_add(12i32.wrapping_mul(months))
        .wrapping_add(793i32.wrapping_mul(months / 1080))
        .wrapping_add(parts / 1080);
    let conj_day = 1i32
        .wrapping_add(29i32.wrapping_mul(months))
        .wrapping_add(hours / 24);
    let conj_parts = 1080i32.wrapping_mul(hours % 24).wrapping_add(parts % 1080);
    let alt = if conj_parts >= 19440
        || (conj_day % 7 == 2 && conj_parts >= 9924 && !hebrew_leap_year(year))
        || (conj_day % 7 == 1 && conj_parts >= 16789 && hebrew_leap_year(year.wrapping_sub(1)))
    {
        conj_day.wrapping_add(1)
    } else {
        conj_day
    };
    if alt % 7 == 0 || alt % 7 == 3 || alt % 7 == 5 {
        alt.wrapping_add(1)
    } else {
        alt
    }
}

fn days_in_hebrew_year(year: i32) -> i32 {
    hebrew_elapsed_days(year.wrapping_add(1)).wrapping_sub(hebrew_elapsed_days(year))
}

fn last_day_of_hebrew_month(month: i32, year: i32) -> i32 {
    let long_heshvan = days_in_hebrew_year(year) % 10 == 5;
    let short_kislev = days_in_hebrew_year(year) % 10 == 3;
    if month == 2
        || month == 4
        || month == 6
        || (month == 8 && !long_heshvan)
        || (month == 9 && short_kislev)
        || month == 10
        || (month == 12 && !hebrew_leap_year(year))
        || month == 13
    {
        29
    } else {
        30
    }
}

fn hebrew_to_absolute(month: i32, day: i32, year: i32) -> i32 {
    let mut n = day;
    if month < 7 {
        for m in 7..=last_month_of_hebrew_year(year) {
            n = n.wrapping_add(last_day_of_hebrew_month(m, year));
        }
        for m in 1..month {
            n = n.wrapping_add(last_day_of_hebrew_month(m, year));
        }
    } else {
        for m in 7..month {
            n = n.wrapping_add(last_day_of_hebrew_month(m, year));
        }
    }
    n.wrapping_add(hebrew_elapsed_days(year))
        .wrapping_add(HEBREW_EPOCH)
}

/// `HebrewDate(int)`: (month, day, year) of an absolute date.
fn hebrew_from_absolute(d: i32) -> (i32, i32, i32) {
    let mut year = d.wrapping_add(HEBREW_EPOCH) / 366;
    while d >= hebrew_to_absolute(7, 1, year.wrapping_add(1)) {
        year = year.wrapping_add(1);
    }
    let mut month = if d < hebrew_to_absolute(1, 1, year) { 7 } else { 1 };
    while d > hebrew_to_absolute(month, last_day_of_hebrew_month(month, year), year) {
        month += 1;
    }
    let day = d.wrapping_sub(hebrew_to_absolute(month, 1, year)).wrapping_add(1);
    (month, day, year)
}

fn last_day_of_gregorian_month(month: i32, year: i32) -> i32 {
    match month {
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `GregorianDate::operator int`: the absolute date of a proleptic Gregorian date.
fn gregorian_to_absolute(month: i32, day: i32, year: i32) -> i32 {
    let mut n = day;
    for m in (1..month).rev() {
        n = n.wrapping_add(last_day_of_gregorian_month(m, year));
    }
    let y = year.wrapping_sub(1);
    n.wrapping_add(365i32.wrapping_mul(y))
        .wrapping_add(y / 4)
        .wrapping_sub(y / 100)
        .wrapping_add(y / 400)
}

/// `Calendar_jewish::mapFromGregorian`.
fn jewish_from_gregorian(f: &mut Fields) {
    let mut y = i32::from(f.year);
    if f.era == 0 {
        y = 1 - y;
    }
    let abs = gregorian_to_absolute(i32::from(f.month) + 1, i32::from(f.day), y);
    let (month, day, year) = hebrew_from_absolute(abs);
    f.era = if year <= 0 { 0 } else { 1 };
    f.month = (month - 1) as i16;
    f.day = day as i16;
    f.year = (if year <= 0 { 1 - year } else { year }) as i16;
}

#[cfg(test)]
mod tests {
    use super::*;

    // New tests: AOO's calendar tests do not cover this; the values are what Calc shows.
    #[test]
    fn serial_dates() {
        assert_eq!(
            date_from_jdn(NULL_DATE_JDN),
            Date {
                year: 1899,
                month: 12,
                day: 30
            }
        );
        assert_eq!(
            date_from_jdn(NULL_DATE_JDN + 37623),
            Date {
                year: 2003,
                month: 1,
                day: 2
            }
        );
        // Calc shows -328849.9992824074 as 08/15/999 00:01:02.
        assert_eq!(
            date_from_jdn(NULL_DATE_JDN - 328850),
            Date {
                year: 999,
                month: 8,
                day: 15
            }
        );
        assert_eq!(
            date_from_jdn(GREGORIAN_CUTOVER_JDN - 1),
            Date {
                year: 1582,
                month: 10,
                day: 4
            }
        );
        assert_eq!(jdn(2003, 1, 2) - NULL_DATE_JDN, 37623);
        assert_eq!(jdn(999, 8, 15) - NULL_DATE_JDN, -328850);
    }

    #[test]
    fn weeks() {
        // 2027-01-02 is a Saturday.
        let j = jdn(2027, 1, 2);
        assert_eq!(weekday(j), 6);
        assert_eq!(week_of_year(j, 0, 1), 1); // en-US
        assert_eq!(week_of_year(j, 1, 4), 53); // ISO: week 53 of 2026
        assert_eq!(week_of_year(jdn(2024, 12, 30), 1, 4), 1);
    }
}
