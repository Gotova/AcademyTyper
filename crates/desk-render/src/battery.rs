//! The battery level shown in the screens' corner, from the battery's voltage (a lithium-ion
//! 18650 cell: about 4.2 V full, 3.3 V empty, the board measures it at GPIO 4).

/// Resting voltage (mV) to level (%), a typical lithium-ion curve; between two points it is linear.
const CURVE: [(u32, u8); 10] = [
    (3300, 0),
    (3400, 3),
    (3500, 7),
    (3600, 15),
    (3700, 30),
    (3800, 50),
    (3900, 65),
    (4000, 80),
    (4100, 90),
    (4200, 100),
];

/// The level in percent for a battery voltage.
pub fn percent(millivolts: u32) -> u8 {
    let (first, last) = (CURVE[0], CURVE[CURVE.len() - 1]);
    if millivolts <= first.0 {
        return first.1;
    }
    if millivolts >= last.0 {
        return last.1;
    }
    let i = CURVE.iter().position(|(mv, _)| *mv > millivolts).unwrap_or(CURVE.len() - 1);
    let ((v0, p0), (v1, p1)) = (CURVE[i - 1], CURVE[i]);
    (p0 as u32 + (millivolts - v0) * (p1 - p0) as u32 / (v1 - v0)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_along_the_curve() {
        assert_eq!(percent(4250), 100);
        assert_eq!(percent(4200), 100);
        assert_eq!(percent(3800), 50);
        assert_eq!(percent(3750), 40);
        assert_eq!(percent(3300), 0);
        assert_eq!(percent(3000), 0);
        let mut last = 0;
        for mv in (3300..=4200).step_by(10) {
            let p = percent(mv);
            assert!(p >= last, "never goes down as the voltage rises ({mv} mV)");
            last = p;
        }
    }
}
