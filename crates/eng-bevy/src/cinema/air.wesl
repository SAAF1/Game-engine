// How much haze lies between the eye and something. `haze.wesl` draws it over everything solid. What is drawn after that
// asks `through_air.wesl`.

struct Air {
    /// Toward the sun.
    sun: vec3<f32>,
    /// One over the metres after which 1/e of the light is left. 0 without haze.
    density: f32,
    /// cd/m² of sunlight in thick haze, averaged over all directions.
    glow: vec3<f32>,
    /// Metres that stay free of haze.
    clear: f32,
    /// Times the sky at the horizon.
    tint: vec3<f32>,
    /// Sine of the angle above the horizon up to which it covers the sky.
    band: f32,
}

/// The share of the light that is left from something `away` from the eye. It falls very slowly at first, so what is near
/// keeps its blacks and colors, and then fast.
fn light_left(air: Air, away: vec3<f32>) -> f32 {
    let far = max(length(away) - air.clear, 0.0) * air.density;
    return exp(-far * far * far);
}

/// Sunlight that the haze sends on to the eye. It sends most of it nearly straight on, so it is brightest toward the sun.
fn sunlit(air: Air, way: vec3<f32>) -> vec3<f32> {
    let bend = 1.36 - 1.2 * dot(way, air.sun);
    return air.glow * (0.64 / (bend * sqrt(bend)));
}
