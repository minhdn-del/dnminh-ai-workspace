//! Figures the machine reports about itself, and how to read the doubtful ones.

/// Degrees Celsius from the tenths of a kelvin Windows publishes for a thermal zone.
pub fn celsius(tenths_of_kelvin: f64) -> f32 {
    (tenths_of_kelvin / 10.0 - 273.15) as f32
}

/// The processor's temperature among the thermal zones of a machine.
///
/// Laptops name their zones freely, so the processor's is the one that says so, or else the
/// hottest. Boards without sensors often publish two dummies that stand at 27.8 and 29.8
/// degrees for ever, and some laptops one at 10; those say nothing. A processor at work is
/// warmer than the room it stands in, so nothing under 15 degrees counts.
pub fn processor_zone(zones: &[(String, f32)]) -> Option<f32> {
    let real = |c: f32| (15.0..125.0).contains(&c) && (c - 27.85).abs() > 0.06 && (c - 29.85).abs() > 0.06;
    let named = |n: &str| {
        let n = n.to_uppercase();
        n.contains("CPU") || n.contains("PROC")
    };
    let sane = || zones.iter().filter(|z| real(z.1));
    sane().filter(|z| named(&z.0)).map(|z| z.1).reduce(f32::max).or_else(|| sane().map(|z| z.1).reduce(f32::max))
}

/// Change per second between two readings of a counter that only grows.
pub fn rate(before: u64, now: u64, secs: f32) -> u64 {
    if secs <= 0.0 || now < before {
        0
    } else {
        ((now - before) as f64 / secs as f64) as u64
    }
}

/// A product name without the marks and filler makers put in it.
pub fn tidy(raw: &str) -> String {
    let mut s = raw.to_owned();
    for mark in ["(R)", "(r)", "(TM)", "(tm)", "(C)", "®", "™"] {
        s = s.replace(mark, " ");
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "12th Gen Intel(R) Core(TM) i7-12700H CPU @ 2.30GHz" as "Intel Core i7-12700H".
pub fn chip_name(raw: &str) -> String {
    let mut s = tidy(raw);
    for cut in [" @", " with ", " w/ "] {
        if let Some(at) = s.find(cut) {
            s.truncate(at);
        }
    }
    let words: Vec<&str> = s.split(' ').collect();
    // "12th Gen" says nothing the model number does not.
    let from = if words.len() > 2 && words[1] == "Gen" && words[0].ends_with("th") { 2 } else { 0 };
    let kept: Vec<&str> =
        words[from..].iter().copied().filter(|w| !matches!(w.to_lowercase().as_str(), "cpu" | "processor" | "apu")).collect();
    kept.join(" ")
}

/// "NVIDIA GeForce RTX 3060 Laptop GPU" as "GeForce RTX 3060": short enough to sit beside a figure.
pub fn card_name(raw: &str) -> String {
    let mut s = tidy(raw);
    if let Some(at) = s.find(" with ") {
        s.truncate(at);
    }
    for tail in [" Laptop GPU", " GPU"] {
        if let Some(cut) = s.strip_suffix(tail) {
            s = cut.to_owned();
        }
    }
    // GeForce, Quadro and RTX say whose they are.
    s.strip_prefix("NVIDIA ").filter(|rest| !rest.is_empty()).map(str::to_owned).unwrap_or(s)
}

/// "3,42" for 3420 MHz.
pub fn ghz(mhz: u32) -> String {
    format!("{:.2}", mhz as f64 / 1000.0).replace('.', ",")
}

/// Is this warm enough to say so? Limits for a processor, a graphics chip and an SSD.
pub fn is_hot(celsius: f32, part: Part) -> bool {
    celsius
        >= match part {
            Part::Processor => 90.0,
            Part::Graphics => 85.0,
            Part::Disk => 70.0,
        }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Processor,
    Graphics,
    Disk,
}

/// Looks in a row a graphics chip has to be up for before its engines are asked.
const STEADY: u8 = 3;

/// Tells a chip at work from one that was only woken for a moment.
///
/// The second chip of a laptop is switched off when nobody needs it, and woken for a second now and
/// then. Asked about its engines just then, Windows answers once the chip is up, which takes up to a
/// second, and until that moment no window in the system can draw.
#[derive(Clone, Copy, Default)]
pub struct Awake(u8);

impl Awake {
    /// Takes in what the chip looks like now; says whether its engines may be asked.
    pub fn look(&mut self, up: bool) -> bool {
        self.0 = if up { (self.0 + 1).min(STEADY) } else { 0 };
        self.0 == STEADY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn z(v: &[(&str, f32)]) -> Vec<(String, f32)> {
        v.iter().map(|(n, c)| (n.to_string(), *c)).collect()
    }

    #[test]
    fn kelvin_to_celsius() {
        assert!((celsius(3331.5) - 60.0).abs() < 0.01);
        assert!((celsius(3010.0) - 27.85).abs() < 0.01);
    }

    #[test]
    fn the_processor_zone_is_the_named_or_the_hottest_one() {
        assert_eq!(processor_zone(&z(&[(r"\_TZ.THM0", 61.0)])), Some(61.0));
        assert_eq!(processor_zone(&z(&[(r"\_TZ.BATZ", 33.0), (r"\_TZ.TZ00", 58.5), (r"\_TZ.LOCZ", 41.0)])), Some(58.5));
        // A zone that names the processor wins over a hotter one beside it.
        assert_eq!(processor_zone(&z(&[(r"\_TZ.GFXZ", 71.0), (r"\_TZ.CPUZ", 64.0)])), Some(64.0));
    }

    #[test]
    fn dummies_and_nonsense_are_not_temperatures() {
        assert_eq!(processor_zone(&z(&[(r"\_TZ.TZ00", 27.85), (r"\_TZ.TZ01", 29.85)])), None);
        assert_eq!(processor_zone(&z(&[(r"\_TZ.TZ00", -273.15), (r"\_TZ.TZ01", 300.0)])), None);
        // A laptop whose only zone says 10 degrees, idle or at full load.
        assert_eq!(processor_zone(&z(&[(r"\_TZ.TZ00", celsius(2832.0))])), None);
        // A real sensor in a cold room still counts.
        assert_eq!(processor_zone(&z(&[(r"\_TZ.TZ00", 18.0)])), Some(18.0));
        assert_eq!(processor_zone(&[]), None);
    }

    #[test]
    fn a_chip_woken_for_a_moment_is_left_alone() {
        let mut a = Awake::default();
        assert!([false, true, false, true, true, false].iter().all(|up| !a.look(*up)));
        // At work it stays up; from the third look on it answers at once.
        assert_eq!([true, true, true, true].map(|up| a.look(up)), [false, false, true, true]);
        assert!(!a.look(false) && !a.look(true));
    }

    #[test]
    fn rates() {
        assert_eq!(rate(1000, 3000, 2.0), 1000);
        assert_eq!(rate(3000, 1000, 1.0), 0);
        assert_eq!(rate(0, 10, 0.0), 0);
    }

    #[test]
    fn names_lose_their_filler() {
        assert_eq!(chip_name("12th Gen Intel(R) Core(TM) i7-12700H"), "Intel Core i7-12700H");
        assert_eq!(chip_name("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz"), "Intel Core i5-8250U");
        assert_eq!(chip_name("AMD Ryzen 7 5800H with Radeon Graphics"), "AMD Ryzen 7 5800H");
        assert_eq!(chip_name("Intel(R) Core(TM) Ultra 7 155H"), "Intel Core Ultra 7 155H");
        assert_eq!(tidy("Intel(R) Iris(R) Xe Graphics"), "Intel Iris Xe Graphics");
        assert_eq!(tidy("  NVIDIA GeForce RTX 3060   Laptop GPU "), "NVIDIA GeForce RTX 3060 Laptop GPU");
        assert_eq!(card_name("NVIDIA GeForce RTX 3060 Laptop GPU"), "GeForce RTX 3060");
        assert_eq!(card_name("NVIDIA GeForce GTX 1650 Ti with Max-Q Design"), "GeForce GTX 1650 Ti");
        assert_eq!(card_name("AMD Radeon(TM) Graphics"), "AMD Radeon Graphics");
        assert_eq!(card_name("NVIDIA"), "NVIDIA");
        assert_eq!(ghz(3420), "3,42");
    }
}
