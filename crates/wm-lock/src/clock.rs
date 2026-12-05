// crates/wm-lock/src/clock.rs

//! Lokalno vrijeme i datum na srpskom (bez zavisnosti od locale podešavanja sistema).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub wday: u32,     // 0 = nedjelja
    pub mday: u32,
    pub month: u32,    // 0 = januar
    pub year: i32,
}

pub fn now() -> Now {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        Now {
            hour: tm.tm_hour as u32,
            minute: tm.tm_min as u32,
            second: tm.tm_sec as u32,
            wday: tm.tm_wday as u32,
            mday: tm.tm_mday as u32,
            month: tm.tm_mon as u32,
            year: tm.tm_year + 1900,
        }
    }
}

// engleski izvor, prevod pri prikazu (isti tekst kao sat na radnoj površini)
const DAYS: [&str; 7] = [n_!("Sunday"), n_!("Monday"), n_!("Tuesday"), n_!("Wednesday"), n_!("Thursday"), n_!("Friday"), n_!("Saturday")];
const MONTHS: [&str; 12] = [n_!("January"), n_!("February"), n_!("March"), n_!("April"), n_!("May"), n_!("June"), n_!("July"),
                            n_!("August"), n_!("September"), n_!("October"), n_!("November"), n_!("December")];

pub fn time_text(n: &Now) -> String {
    format!("{:02}:{:02}", n.hour, n.minute)
}

pub fn date_text(n: &Now) -> String {
    // %1 dan u nedelji, %2 dan u mesecu, %3 mesec: en „Thursday, November 19“, sr „Četvrtak, 19. novembar“
    tr!("%1, %3 %2", wm_i18n::tr(DAYS[(n.wday % 7) as usize]), n.mday, wm_i18n::tr(MONTHS[(n.month % 12) as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_and_time_in_both_languages() {
        let n = Now { hour: 7, minute: 5, second: 0, wday: 4, mday: 19, month: 10, year: 2026 };
        assert_eq!(time_text(&n), "07:05");
        wm_i18n::set_language("en");
        assert_eq!(date_text(&n), "Thursday, November 19");
        wm_i18n::set_language("sr@latin");
        assert_eq!(date_text(&n), "Četvrtak, 19. novembar");
        let n = Now { wday: 0, mday: 1, month: 0, ..n };
        assert_eq!(date_text(&n), "Nedelja, 1. januar");
        wm_i18n::set_language("en");
    }

    #[test]
    fn now_is_sane() {
        let n = now();
        assert!(n.hour < 24 && n.minute < 60 && (1..=31).contains(&n.mday) && n.year >= 2024);
    }
}
