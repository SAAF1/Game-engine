//! Published formulas for sight, moisture and temperature. Each function names its source.

/// How far one can see, metres, through air that is clear to `clear_m` when it doesn't rain.
///
/// Sight ends where contrast drops to 2 %: H. Koschmieder (1924), range = 3.912 / extinction.
/// Rain adds 1.076 R^0.67 dB/km: Recommendation ITU-R P.1814 (2007), after M. Carbonneau.
pub fn visibility(clear_m: f64, rain_mm_h: f64) -> f64 {
    const LIMIT: f64 = 3.912;
    const DB_PER_NEPER: f64 = 4.342_944_819;
    let rain_per_km = 1.076 * libm::pow(rain_mm_h.max(0.0), 0.67) / DB_PER_NEPER;
    LIMIT / (LIMIT / clear_m + rain_per_km / 1000.0)
}

/// Pressure of water vapour in saturated air, hPa: O. A. Alduchov and R. E. Eskridge (1996), "Improved Magnus
/// form approximation of saturation vapor pressure", Journal of Applied Meteorology 35.
pub fn saturation_hpa(celsius: f64) -> f64 {
    6.1094 * libm::exp(17.625 * celsius / (celsius + 243.04))
}

/// How fast wind and dry air dry a wet surface in the shade, mm of water per hour.
///
/// H. L. Penman (1948), "Natural evaporation from open water, bare soil and grass": 0.35 (1 + 0.54 u) (es - e) mm
/// per day, with the wind 2 m up in m/s and pressures in mm of mercury. Sunshine would add to this.
pub fn drying_mm_h(celsius: f64, humidity: f64, wind_2m: f64) -> f64 {
    const MMHG_PER_HPA: f64 = 0.750_062;
    let gap = saturation_hpa(celsius) * (1.0 - humidity) * MMHG_PER_HPA;
    0.35 * (1.0 + 0.54 * wind_2m) * gap / 24.0
}

/// How much colder it is `height` metres up than 2 m up, degrees: ISO 2533 / ICAO standard atmosphere, 6.5 per km up
/// to 11 km and no change above, where airliners fly.
pub fn cooling(height: f64) -> f64 {
    0.0065 * (height.clamp(0.0, 11_000.0) - 2.0)
}
