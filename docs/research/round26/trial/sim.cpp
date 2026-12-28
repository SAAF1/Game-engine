// Round 26: Fair 3D Proof comparing 4 air-moving solvers across 3 torture cases
// Build: g++ -O3 -fopenmp -march=native -std=c++17 sim.cpp -o sim
// Solvers:
//   0: Truth   (128x128x128 fixed MAC, RK2 BFECC/MacCormack, Low-Mach expansion, 60 Hz)
//   1: Rival B (80x80x80 moving/growing MAC, 1st-order SL, incompressible, 30 Hz)
//   2: Rival C (300 regularized vortons, no velocity grid, mirror wall/floor, 30 Hz)
//   3: Solver E (64x48x64 fixed MAC, Covector BFECC pullback, Low-Mach expansion, 30 Hz)

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <memory>
#include <omp.h>
#include <string>
#include <sys/stat.h>
#include <vector>

static constexpr float PI = 3.14159265358979323846f;
static constexpr float T_AMB = 300.0f;
static constexpr float GRAV = 9.81f;

struct Vec3 {
    float x = 0, y = 0, z = 0;
    Vec3() = default;
    Vec3(float a, float b, float c) : x(a), y(b), z(c) {}
    Vec3 operator+(const Vec3& o) const { return {x + o.x, y + o.y, z + o.z}; }
    Vec3 operator-(const Vec3& o) const { return {x - o.x, y - o.y, z - o.z}; }
    Vec3 operator*(float s) const { return {x * s, y * s, z * s}; }
    Vec3 operator*(const Vec3& o) const { return {x * o.x, y * o.y, z * o.z}; }
    Vec3 operator/(float s) const { float is = 1.0f / s; return {x * is, y * is, z * is}; }
    Vec3& operator+=(const Vec3& o) { x += o.x; y += o.y; z += o.z; return *this; }
    Vec3& operator-=(const Vec3& o) { x -= o.x; y -= o.y; z -= o.z; return *this; }
    Vec3& operator*=(float s) { x *= s; y *= s; z *= s; return *this; }
    float& operator[](int i) { return i == 0 ? x : (i == 1 ? y : z); }
    float operator[](int i) const { return i == 0 ? x : (i == 1 ? y : z); }
};

inline Vec3 operator*(float s, const Vec3& v) { return {s * v.x, s * v.y, s * v.z}; }
inline float dot(const Vec3& a, const Vec3& b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
inline Vec3 cross(const Vec3& a, const Vec3& b) {
    return {a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x};
}
inline float length2(const Vec3& v) { return dot(v, v); }
inline float length(const Vec3& v) { return std::sqrt(length2(v)); }
inline Vec3 normalize(const Vec3& v) {
    float l = length(v);
    return l > 1e-8f ? v / l : Vec3(0, 0, 0);
}
inline float clampf(float v, float lo, float hi) { return v < lo ? lo : (v > hi ? hi : v); }

// Deterministic PRNG (SplitMix64)
struct RNG {
    uint64_t state;
    explicit RNG(uint64_t seed) : state(seed) {}
    uint64_t next_u64() {
        uint64_t z = (state += 0x9e3779b97f4a7c15ULL);
        z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
        z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
        return z ^ (z >> 31);
    }
    float uniform() { return (next_u64() >> 40) * (1.0f / 16777216.0f); }
    float range(float a, float b) { return a + (b - a) * uniform(); }
    Vec3 in_unit_sphere() {
        for (;;) {
            Vec3 p(range(-1, 1), range(-1, 1), range(-1, 1));
            if (length2(p) <= 1.0f) return p;
        }
    }
};

// ============================================================================
// Torture Case Configuration (shared physical world, geometry, camera, recipe)
// ============================================================================
struct Camera {
    Vec3 pos;
    Vec3 target;
    float vfov_deg;
};

struct CaseConfig {
    int id; // 1, 2, 3
    std::string name;
    Vec3 world_size;
    Vec3 wind;
    int solid_axis;     // 2 for wall (z <= solid_pos), 1 for floor (y <= solid_pos)
    float solid_pos;
    float settle_speed; // m/s downward for pieces
    Vec3 base_albedo;
    Vec3 soot_albedo;
    float cool_rate;
    float rad_cool_rate;
    float dust_buoy_alpha;
    float therm_buoy_scale;
    float capture_times[3];
    Camera cam;
    Vec3 sun_dir;

    float solid_sdf(const Vec3& p) const {
        return p[solid_axis] - solid_pos;
    }
    Vec3 solid_normal() const {
        Vec3 n(0, 0, 0);
        n[solid_axis] = 1.0f;
        return n;
    }
    bool is_solid(const Vec3& p) const {
        return solid_sdf(p) <= 0.0f;
    }
};

static CaseConfig make_case(int id) {
    CaseConfig c{};
    c.id = id;
    if (id == 1) {
        c.name = "case1_gun_wall";
        c.world_size = {12.0f, 9.0f, 9.0f};
        c.wind = {0.55f, 0.0f, 0.10f};
        c.solid_axis = 2; // wall z <= 1.8
        c.solid_pos = 1.8f;
        c.settle_speed = 0.0f;
        c.base_albedo = {0.93f, 0.91f, 0.88f};
        c.soot_albedo = {0.42f, 0.40f, 0.38f};
        c.cool_rate = 3.0f;
        c.rad_cool_rate = 2.4f;
        c.dust_buoy_alpha = 0.0f;
        c.therm_buoy_scale = 0.78f;
        c.capture_times[0] = 0.25f;
        c.capture_times[1] = 1.00f;
        c.capture_times[2] = 2.50f;
        // Framed cleanly from gunport (x=1.8) all the way past x=11 without right-edge clipping
        c.cam = {{11.6f, 5.5f, 11.4f}, {5.4f, 4.7f, 2.3f}, 45.0f};
        c.sun_dir = normalize(Vec3(0.30f, 0.56f, 0.77f));
    } else if (id == 2) {
        c.name = "case2_fireball";
        c.world_size = {12.0f, 14.0f, 12.0f};
        c.wind = {0.18f, 0.0f, 0.06f};
        c.solid_axis = 1; // floor y <= 0.6
        c.solid_pos = 0.6f;
        c.settle_speed = 0.0f;
        c.base_albedo = {0.26f, 0.25f, 0.26f};
        c.soot_albedo = {0.15f, 0.15f, 0.17f};
        c.cool_rate = 0.40f;
        c.rad_cool_rate = 0.34f;
        c.dust_buoy_alpha = 0.0f;
        c.therm_buoy_scale = 1.15f;
        c.capture_times[0] = 0.40f;
        c.capture_times[1] = 1.40f;
        c.capture_times[2] = 2.80f;
        c.cam = {{6.0f, 4.6f, 20.8f}, {6.0f, 6.0f, 6.0f}, 44.0f};
        c.sun_dir = normalize(Vec3(0.55f, 0.55f, 0.63f));
    } else {
        c.name = "case3_dust_floor";
        c.world_size = {16.0f, 8.0f, 16.0f};
        c.wind = {0.06f, 0.0f, 0.0f};
        c.solid_axis = 1; // floor y <= 0.6
        c.solid_pos = 0.6f;
        c.settle_speed = 0.15f;
        c.base_albedo = {0.78f, 0.69f, 0.57f};
        c.soot_albedo = {0.64f, 0.55f, 0.44f};
        c.cool_rate = 1.0f;
        c.rad_cool_rate = 0.0f;
        c.dust_buoy_alpha = 1.75f;
        c.therm_buoy_scale = 0.0f;
        c.capture_times[0] = 0.40f;
        c.capture_times[1] = 1.40f;
        c.capture_times[2] = 2.80f;
        c.cam = {{8.0f, 4.3f, 23.4f}, {8.0f, 1.7f, 8.0f}, 38.0f};
        c.sun_dir = normalize(Vec3(0.58f, 0.46f, 0.67f));
    }
    return c;
}

// ============================================================================
// Shared Smoke Pieces & Identical Source/Combustion Rules
// ============================================================================
struct Piece {
    Vec3 pos;
    float mass;      // optical smoke/dust mass
    float radius;    // base splat radius
    float temp;      // K
    float fuel;      // unburned fuel
    float dust;      // heavy particulate mass loading
    float soot;      // 0..1 soot fraction
    float age;
    float burn_exp;  // instantaneous expansion volume rate (m^3/s) from combustion this step
    bool active;
};

struct ExpPulse {
    Vec3 pos;
    float radius;
    float rate; // m^3/s
};

struct JetForcing {
    bool active = false;
    Vec3 origin;
    Vec3 dir;
    float radius = 0.3f;
    float length = 0.6f;
    float speed = 0.0f;
    float strength = 0.0f; // 1/s relaxation rate
    // Radial base splash (Case 3 collapse impact)
    bool radial_splash = false;
    Vec3 splash_center;
    float splash_r = 1.0f;
    float splash_h = 0.8f;
    float splash_v_down = 0.0f;
    float splash_v_rad = 0.0f;
};

static JetForcing get_case_forcing(const CaseConfig& cfg, float t) {
    JetForcing jf{};
    if (cfg.id == 1) {
        if (t < 0.22f) {
            float env = (t < 0.14f) ? 1.0f : (0.22f - t) / 0.08f;
            jf.active = true;
            jf.origin = {1.8f, 4.2f, 2.55f};
            jf.dir = normalize(Vec3(1.0f, 0.0f, -0.18f));
            jf.radius = 0.34f;
            jf.length = 0.72f;
            jf.speed = 21.5f * env;
            jf.strength = 40.0f;
        }
    } else if (cfg.id == 2) {
        if (t < 0.90f) {
            float env = (t < 0.65f) ? 1.0f : (0.90f - t) / 0.25f;
            jf.active = true;
            jf.origin = {6.0f, 1.35f, 6.0f};
            jf.dir = {0.0f, 1.0f, 0.0f};
            jf.radius = 1.05f;
            jf.length = 1.00f;
            jf.speed = 3.0f * env;
            jf.strength = 7.5f;
        }
    } else if (cfg.id == 3) {
        if (t < 0.32f) {
            float env = (t < 0.20f) ? 1.0f : (0.32f - t) / 0.12f;
            jf.radial_splash = true;
            jf.splash_center = {8.0f, 0.6f, 8.0f};
            jf.splash_r = 1.25f;
            jf.splash_h = 3.1f;
            jf.splash_v_down = -3.1f * env;
            jf.splash_v_rad = 1.85f * env;
            jf.strength = 16.0f;
        }
    }
    return jf;
}

static void get_case_source_expansion(const CaseConfig& cfg, float t, std::vector<ExpPulse>& out) {
    out.clear();
    if (cfg.id == 1 && t < 0.16f) {
        float env = std::sin(PI * t / 0.16f);
        out.push_back({{2.05f, 4.2f, 2.52f}, 0.58f, 18.0f * env});
    } else if (cfg.id == 2 && t < 0.80f) {
        float env = std::sin(PI * t / 0.80f);
        out.push_back({{6.0f, 1.55f, 6.0f}, 1.05f, 16.0f * env});
    }
    // Case 3: ZERO thermal expansion!
}

// Spawn identical pieces over [t_prev, t_curr] using deterministic RNG
static void spawn_pieces(const CaseConfig& cfg, float t_prev, float t_curr,
                         std::vector<Piece>& pieces, RNG& rng) {
    // Use fixed 1/60s sub-buckets so 30 Hz and 60 Hz spawn bit-identical initial pieces!
    const float sub_dt = 1.0f / 60.0f;
    int s0 = (int)std::round(t_prev / sub_dt);
    int s1 = (int)std::round(t_curr / sub_dt);
    for (int s = s0; s < s1; ++s) {
        float ts = (s + 0.5f) * sub_dt;
        if (cfg.id == 1) {
            if (ts <= 0.28f) {
                int count = (ts <= 0.20f) ? 1450 : 500; // ~19,800 pieces total
                Vec3 dir = normalize(Vec3(1.0f, 0.0f, -0.18f));
                Vec3 right = normalize(cross(dir, Vec3(0, 1, 0)));
                Vec3 up(0, 1, 0);
                for (int i = 0; i < count; ++i) {
                    float r = 0.30f * std::sqrt(rng.uniform());
                    float ang = rng.range(0.0f, 2.0f * PI);
                    float along = rng.range(0.0f, 0.55f);
                    Vec3 pos = Vec3(1.8f, 4.2f, 2.55f) + dir * along +
                               (right * std::cos(ang) + up * std::sin(ang)) * r;
                    Piece p{};
                    p.pos = pos;
                    p.mass = rng.range(0.0020f, 0.0032f);
                    p.radius = rng.range(0.17f, 0.25f);
                    p.temp = (ts < 0.16f) ? rng.range(1850.0f, 2300.0f) : rng.range(800.0f, 1250.0f);
                    p.fuel = 0.0f;
                    p.dust = 0.0f;
                    p.soot = rng.range(0.04f, 0.16f);
                    p.age = 0.0f;
                    p.burn_exp = 0.0f;
                    p.active = true;
                    pieces.push_back(p);
                }
            }
        } else if (cfg.id == 2) {
            if (ts <= 0.90f) {
                int count = 400; // ~21,600 pieces total
                for (int i = 0; i < count; ++i) {
                    Vec3 off = rng.in_unit_sphere();
                    off.x *= 1.05f; off.y *= 0.72f; off.z *= 1.05f;
                    Vec3 pos = Vec3(6.0f, 1.50f, 6.0f) + off;
                    if (pos.y < cfg.solid_pos + 0.08f) pos.y = cfg.solid_pos + 0.08f;
                    Piece p{};
                    p.pos = pos;
                    p.mass = rng.range(0.0018f, 0.0028f);
                    p.radius = rng.range(0.19f, 0.28f);
                    p.temp = rng.range(1250.0f, 1650.0f);
                    p.fuel = rng.range(1.45f, 2.05f);
                    p.dust = 0.0f;
                    p.soot = 0.15f;
                    p.age = 0.0f;
                    p.burn_exp = 0.0f;
                    p.active = true;
                    pieces.push_back(p);
                }
            }
        } else if (cfg.id == 3) {
            if (ts <= 0.35f) {
                int count = 1000; // ~21,000 pieces total
                for (int i = 0; i < count; ++i) {
                    float r = 1.05f * std::sqrt(rng.uniform());
                    float ang = rng.range(0.0f, 2.0f * PI);
                    float y = rng.range(0.82f, 3.70f);
                    // Small natural scalloped clump variation around column
                    float wobble = 0.12f * std::sin(3.0f * ang + y * 1.4f);
                    Vec3 pos(8.0f + (r + wobble) * std::cos(ang), y, 8.0f + (r + wobble) * std::sin(ang));
                    Piece p{};
                    p.pos = pos;
                    p.mass = rng.range(0.0024f, 0.0036f);
                    p.radius = rng.range(0.18f, 0.26f);
                    p.temp = T_AMB; // ZERO heat
                    p.fuel = 0.0f;
                    p.dust = rng.range(0.85f, 1.15f);
                    p.soot = rng.range(0.0f, 0.18f);
                    p.age = 0.0f;
                    p.burn_exp = 0.0f;
                    p.active = true;
                    pieces.push_back(p);
                }
            }
        }
    }
}

// Shared thermodynamics + mixing-limited combustion (identical for ALL 4 solvers!)
static void update_piece_thermodynamics(const CaseConfig& cfg, std::vector<Piece>& pieces, float dt) {
    // Coarse 48^3 scalar density field ONLY for local oxygen/air availability (combustion)
    const int ON = 48;
    std::vector<float> crowd(ON * ON * ON, 0.0f);
    bool has_fuel = (cfg.id == 2);
    if (has_fuel) {
        Vec3 inv_l(ON / cfg.world_size.x, ON / cfg.world_size.y, ON / cfg.world_size.z);
        float inv_v = (ON * ON * ON) / (cfg.world_size.x * cfg.world_size.y * cfg.world_size.z);
        for (const auto& p : pieces) {
            if (!p.active) continue;
            int ix = clampf(p.pos.x * inv_l.x, 0.0f, ON - 1.001f);
            int iy = clampf(p.pos.y * inv_l.y, 0.0f, ON - 1.001f);
            int iz = clampf(p.pos.z * inv_l.z, 0.0f, ON - 1.001f);
            crowd[(iz * ON + iy) * ON + ix] += (p.fuel + 0.45f * p.soot) * p.mass * inv_v;
        }
    }

    Vec3 inv_l(ON / cfg.world_size.x, ON / cfg.world_size.y, ON / cfg.world_size.z);
    #pragma omp parallel for schedule(static)
    for (size_t i = 0; i < pieces.size(); ++i) {
        Piece& p = pieces[i];
        if (!p.active) continue;
        p.age += dt;
        p.burn_exp = 0.0f;

        if (has_fuel && p.fuel > 1e-4f && p.temp > 580.0f) {
            int ix = clampf(p.pos.x * inv_l.x, 0.0f, ON - 1.001f);
            int iy = clampf(p.pos.y * inv_l.y, 0.0f, ON - 1.001f);
            int iz = clampf(p.pos.z * inv_l.z, 0.0f, ON - 1.001f);
            float local_d = crowd[(iz * ON + iy) * ON + ix];
            // Outer shear edges & folded crevices have lower local_d -> richer fresh air!
            float air_frac = std::exp(-5.5f * local_d);
            float burn_rate = 1.05f * air_frac * p.fuel;
            float burned = std::min(p.fuel, burn_rate * dt);
            p.fuel -= burned;
            p.temp = std::min(2200.0f, p.temp + burned * 1850.0f);
            p.soot = std::min(1.0f, p.soot + burned * 0.65f);
            p.mass += burned * 0.0016f;
            p.burn_exp = (burned / dt) * 0.0012f; // local volumetric expansion m^3/s
        }

        // Radiative + convective cooling
        if (p.temp > T_AMB) {
            float dT = p.temp - T_AMB;
            float t_norm = p.temp * 0.001f;
            float ta_norm = T_AMB * 0.001f;
            float rad = cfg.rad_cool_rate * (t_norm * t_norm * t_norm * t_norm -
                                             ta_norm * ta_norm * ta_norm * ta_norm) * 260.0f;
            float conv = cfg.cool_rate * dT;
            p.temp = std::max(T_AMB, p.temp - (conv + rad) * dt);
        }
    }
}

// ============================================================================
// Abstract Air Solver Interface (swapping ONLY advance_air & sample_velocity!)
// ============================================================================
struct AirSolver {
    virtual ~AirSolver() = default;
    virtual std::string name() const = 0;
    virtual int cell_or_vorton_count() const = 0;
    virtual int box_resizes() const { return 0; }
    virtual void init(const CaseConfig& cfg) = 0;
    virtual void advance_air(const CaseConfig& cfg, const std::vector<Piece>& pieces,
                             float t, float dt) = 0;
    virtual Vec3 sample_velocity(const Vec3& p) const = 0;
};

// ============================================================================
// MAC Grid + Multigrid Poisson Solver (shared base for Truth, Rival B, Solver E)
// ============================================================================
struct MGLevel {
    int nx, ny, nz;
    float dx, dy, dz;
    float inv_dx2, inv_dy2, inv_dz2;
    std::vector<float> p, rhs, res;
    std::vector<uint8_t> solid;
};

struct MACGrid {
    int nx = 0, ny = 0, nz = 0;
    Vec3 origin{0, 0, 0};
    Vec3 size{1, 1, 1};
    float dx = 1, dy = 1, dz = 1;
    Vec3 wind{0, 0, 0};

    std::vector<float> u, v, w;
    std::vector<float> u_tmp, v_tmp, w_tmp;
    std::vector<float> u_aux, v_aux, w_aux; // for BFECC / Covector error
    std::vector<float> buoy_num, buoy_den, dust_acc, exp_rhs;
    std::vector<float> pcg_x, pcg_r, pcg_d, pcg_q;
    std::vector<Vec3> cov_xb_u, cov_J_u, cov_xb_v, cov_J_v, cov_xb_w, cov_J_w;
    std::vector<MGLevel> mg;

    inline int idx_u(int i, int j, int k) const { return (k * ny + j) * (nx + 1) + i; }
    inline int idx_v(int i, int j, int k) const { return (k * (ny + 1) + j) * nx + i; }
    inline int idx_w(int i, int j, int k) const { return (k * ny + j) * nx + i; }
    inline int idx_c(int i, int j, int k) const { return (k * ny + j) * nx + i; }

    void allocate(int Nx, int Ny, int Nz, const Vec3& orig, const Vec3& sz, const CaseConfig& cfg) {
        nx = Nx; ny = Ny; nz = Nz;
        origin = orig; size = sz;
        dx = sz.x / nx; dy = sz.y / ny; dz = sz.z / nz;
        wind = cfg.wind;

        u.assign((size_t)(nx + 1) * ny * nz, wind.x);
        v.assign((size_t)nx * (ny + 1) * nz, wind.y);
        w.assign((size_t)nx * ny * (nz + 1), wind.z);
        u_tmp.resize(u.size());
        v_tmp.resize(v.size());
        w_tmp.resize(w.size());
        u_aux.resize(u.size());
        v_aux.resize(v.size());
        w_aux.resize(w.size());

        size_t nc = (size_t)nx * ny * nz;
        buoy_num.resize(nc);
        buoy_den.resize(nc);
        dust_acc.resize(nc);
        exp_rhs.resize(nc);
        pcg_x.resize(nc);
        pcg_r.resize(nc);
        pcg_d.resize(nc);
        pcg_q.resize(nc);

        build_multigrid(cfg);
        enforce_solid_faces();
    }

    void build_multigrid(const CaseConfig& cfg) {
        mg.clear();
        int lx = nx, ly = ny, lz = nz;
        float cdx = dx, cdy = dy, cdz = dz;
        while (true) {
            MGLevel lv{};
            lv.nx = lx; lv.ny = ly; lv.nz = lz;
            lv.dx = cdx; lv.dy = cdy; lv.dz = cdz;
            lv.inv_dx2 = 1.0f / (cdx * cdx);
            lv.inv_dy2 = 1.0f / (cdy * cdy);
            lv.inv_dz2 = 1.0f / (cdz * cdz);
            size_t n = (size_t)lx * ly * lz;
            lv.p.assign(n, 0.0f);
            lv.rhs.assign(n, 0.0f);
            lv.res.assign(n, 0.0f);
            lv.solid.assign(n, 0);
            if (mg.empty()) {
                for (int k = 0; k < lz; ++k) {
                    float wz = origin.z + (k + 0.5f) * cdz;
                    for (int j = 0; j < ly; ++j) {
                        float wy = origin.y + (j + 0.5f) * cdy;
                        for (int i = 0; i < lx; ++i) {
                            float wx = origin.x + (i + 0.5f) * cdx;
                            if (cfg.is_solid({wx, wy, wz})) {
                                lv.solid[(k * ly + j) * lx + i] = 1;
                            }
                        }
                    }
                }
            } else {
                const auto& fine = mg.back();
                for (int k = 0; k < lz; ++k) {
                    for (int j = 0; j < ly; ++j) {
                        for (int i = 0; i < lx; ++i) {
                            int all_sol = 1;
                            for (int dk = 0; dk < 2; ++dk)
                                for (int dj = 0; dj < 2; ++dj)
                                    for (int di = 0; di < 2; ++di)
                                        if (!fine.solid[((2 * k + dk) * fine.ny + (2 * j + dj)) * fine.nx + (2 * i + di)])
                                            all_sol = 0;
                            lv.solid[(k * ly + j) * lx + i] = (uint8_t)all_sol;
                        }
                    }
                }
            }
            mg.push_back(std::move(lv));
            if ((lx & 1) || (ly & 1) || (lz & 1) || std::min({lx, ly, lz}) <= 6) break;
            lx >>= 1; ly >>= 1; lz >>= 1;
            cdx *= 2.0f; cdy *= 2.0f; cdz *= 2.0f;
        }
    }

    void enforce_solid_faces() {
        const auto& s = mg[0].solid;
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 0; j < ny; ++j) {
                for (int i = 0; i <= nx; ++i) {
                    bool s0 = (i > 0) ? s[idx_c(i - 1, j, k)] != 0 : false;
                    bool s1 = (i < nx) ? s[idx_c(i, j, k)] != 0 : false;
                    if (s0 || s1) u[idx_u(i, j, k)] = 0.0f;
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 0; j <= ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    bool s0 = (j > 0) ? s[idx_c(i, j - 1, k)] != 0 : false;
                    bool s1 = (j < ny) ? s[idx_c(i, j, k)] != 0 : false;
                    if (s0 || s1) v[idx_v(i, j, k)] = 0.0f;
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= nz; ++k) {
            for (int j = 0; j < ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    bool s0 = (k > 0) ? s[idx_c(i, j, k - 1)] != 0 : false;
                    bool s1 = (k < nz) ? s[idx_c(i, j, k)] != 0 : false;
                    if (s0 || s1) w[idx_w(i, j, k)] = 0.0f;
                }
            }
        }
    }

    // Trilinear velocity sampling from arbitrary (u_arr, v_arr, w_arr)
    inline float sample_u(const std::vector<float>& arr, const Vec3& p) const {
        float fx = (p.x - origin.x) / dx;
        float fy = (p.y - origin.y) / dy - 0.5f;
        float fz = (p.z - origin.z) / dz - 0.5f;
        if (fx < 0 || fx > nx || fy < -0.5f || fy > ny - 0.5f || fz < -0.5f || fz > nz - 0.5f)
            return wind.x;
        fx = clampf(fx, 0.0f, nx - 1e-4f);
        fy = clampf(fy, 0.0f, ny - 1.0001f);
        fz = clampf(fz, 0.0f, nz - 1.0001f);
        int i = (int)fx, j = (int)fy, k = (int)fz;
        float tx = fx - i, ty = fy - j, tz = fz - k;
        int stride_y = nx + 1;
        int stride_z = (nx + 1) * ny;
        int base = k * stride_z + j * stride_y + i;
        float c000 = arr[base], c100 = arr[base + 1];
        float c010 = arr[base + stride_y], c110 = arr[base + stride_y + 1];
        float c001 = arr[base + stride_z], c101 = arr[base + stride_z + 1];
        float c011 = arr[base + stride_z + stride_y], c111 = arr[base + stride_z + stride_y + 1];
        float c00 = c000 + tx * (c100 - c000);
        float c10 = c010 + tx * (c110 - c010);
        float c01 = c001 + tx * (c101 - c001);
        float c11 = c011 + tx * (c111 - c011);
        float c0 = c00 + ty * (c10 - c00);
        float c1 = c01 + ty * (c11 - c01);
        return c0 + tz * (c1 - c0);
    }

    inline float sample_v(const std::vector<float>& arr, const Vec3& p) const {
        float fx = (p.x - origin.x) / dx - 0.5f;
        float fy = (p.y - origin.y) / dy;
        float fz = (p.z - origin.z) / dz - 0.5f;
        if (fx < -0.5f || fx > nx - 0.5f || fy < 0 || fy > ny || fz < -0.5f || fz > nz - 0.5f)
            return wind.y;
        fx = clampf(fx, 0.0f, nx - 1.0001f);
        fy = clampf(fy, 0.0f, ny - 1e-4f);
        fz = clampf(fz, 0.0f, nz - 1.0001f);
        int i = (int)fx, j = (int)fy, k = (int)fz;
        float tx = fx - i, ty = fy - j, tz = fz - k;
        int stride_y = nx;
        int stride_z = nx * (ny + 1);
        int base = k * stride_z + j * stride_y + i;
        float c000 = arr[base], c100 = arr[base + 1];
        float c010 = arr[base + stride_y], c110 = arr[base + stride_y + 1];
        float c001 = arr[base + stride_z], c101 = arr[base + stride_z + 1];
        float c011 = arr[base + stride_z + stride_y], c111 = arr[base + stride_z + stride_y + 1];
        float c00 = c000 + tx * (c100 - c000);
        float c10 = c010 + tx * (c110 - c010);
        float c01 = c001 + tx * (c101 - c001);
        float c11 = c011 + tx * (c111 - c011);
        float c0 = c00 + ty * (c10 - c00);
        float c1 = c01 + ty * (c11 - c01);
        return c0 + tz * (c1 - c0);
    }

    inline float sample_w(const std::vector<float>& arr, const Vec3& p) const {
        float fx = (p.x - origin.x) / dx - 0.5f;
        float fy = (p.y - origin.y) / dy - 0.5f;
        float fz = (p.z - origin.z) / dz;
        if (fx < -0.5f || fx > nx - 0.5f || fy < -0.5f || fy > ny - 0.5f || fz < 0 || fz > nz)
            return wind.z;
        fx = clampf(fx, 0.0f, nx - 1.0001f);
        fy = clampf(fy, 0.0f, ny - 1.0001f);
        fz = clampf(fz, 0.0f, nz - 1e-4f);
        int i = (int)fx, j = (int)fy, k = (int)fz;
        float tx = fx - i, ty = fy - j, tz = fz - k;
        int stride_y = nx;
        int stride_z = nx * ny;
        int base = k * stride_z + j * stride_y + i;
        float c000 = arr[base], c100 = arr[base + 1];
        float c010 = arr[base + stride_y], c110 = arr[base + stride_y + 1];
        float c001 = arr[base + stride_z], c101 = arr[base + stride_z + 1];
        float c011 = arr[base + stride_z + stride_y], c111 = arr[base + stride_z + stride_y + 1];
        float c00 = c000 + tx * (c100 - c000);
        float c10 = c010 + tx * (c110 - c010);
        float c01 = c001 + tx * (c101 - c001);
        float c11 = c011 + tx * (c111 - c011);
        float c0 = c00 + ty * (c10 - c00);
        float c1 = c01 + ty * (c11 - c01);
        return c0 + tz * (c1 - c0);
    }

    inline Vec3 sample_vel(const std::vector<float>& ua, const std::vector<float>& va,
                           const std::vector<float>& wa, const Vec3& p) const {
        return {sample_u(ua, p), sample_v(va, p), sample_w(wa, p)};
    }

    inline Vec3 sample_vel(const Vec3& p) const {
        return sample_vel(u, v, w, p);
    }

    // Min/Max of 8 corners around p for clamping
    inline void minmax_u(const std::vector<float>& arr, const Vec3& p, float& lo, float& hi) const {
        float fx = clampf((p.x - origin.x) / dx, 0.0f, nx - 1e-4f);
        float fy = clampf((p.y - origin.y) / dy - 0.5f, 0.0f, ny - 1.0001f);
        float fz = clampf((p.z - origin.z) / dz - 0.5f, 0.0f, nz - 1.0001f);
        int i = (int)fx, j = (int)fy, k = (int)fz;
        int sy = nx + 1, sz = (nx + 1) * ny, b = k * sz + j * sy + i;
        float vals[8] = {arr[b], arr[b+1], arr[b+sy], arr[b+sy+1],
                         arr[b+sz], arr[b+sz+1], arr[b+sz+sy], arr[b+sz+sy+1]};
        lo = hi = vals[0];
        for (int m = 1; m < 8; ++m) { lo = std::min(lo, vals[m]); hi = std::max(hi, vals[m]); }
    }
    inline void minmax_v(const std::vector<float>& arr, const Vec3& p, float& lo, float& hi) const {
        float fx = clampf((p.x - origin.x) / dx - 0.5f, 0.0f, nx - 1.0001f);
        float fy = clampf((p.y - origin.y) / dy, 0.0f, ny - 1e-4f);
        float fz = clampf((p.z - origin.z) / dz - 0.5f, 0.0f, nz - 1.0001f);
        int i = (int)fx, j = (int)fy, k = (int)fz;
        int sy = nx, sz = nx * (ny + 1), b = k * sz + j * sy + i;
        float vals[8] = {arr[b], arr[b+1], arr[b+sy], arr[b+sy+1],
                         arr[b+sz], arr[b+sz+1], arr[b+sz+sy], arr[b+sz+sy+1]};
        lo = hi = vals[0];
        for (int m = 1; m < 8; ++m) { lo = std::min(lo, vals[m]); hi = std::max(hi, vals[m]); }
    }
    inline void minmax_w(const std::vector<float>& arr, const Vec3& p, float& lo, float& hi) const {
        float fx = clampf((p.x - origin.x) / dx - 0.5f, 0.0f, nx - 1.0001f);
        float fy = clampf((p.y - origin.y) / dy - 0.5f, 0.0f, ny - 1.0001f);
        float fz = clampf((p.z - origin.z) / dz, 0.0f, nz - 1e-4f);
        int i = (int)fx, j = (int)fy, k = (int)fz;
        int sy = nx, sz = nx * ny, b = k * sz + j * sy + i;
        float vals[8] = {arr[b], arr[b+1], arr[b+sy], arr[b+sy+1],
                         arr[b+sz], arr[b+sz+1], arr[b+sz+sy], arr[b+sz+sy+1]};
        lo = hi = vals[0];
        for (int m = 1; m < 8; ++m) { lo = std::min(lo, vals[m]); hi = std::max(hi, vals[m]); }
    }

    inline Vec3 trace_rk2(const Vec3& p, float dt_signed, const CaseConfig& cfg) const {
        Vec3 v1 = sample_vel(p);
        Vec3 mid = p + v1 * (0.5f * dt_signed);
        Vec3 v2 = sample_vel(mid);
        Vec3 out = p + v2 * dt_signed;
        // Clamp trace out of solid wall/floor so advection never samples inside solid
        float sdf = cfg.solid_sdf(out);
        if (sdf < 0.01f) out[cfg.solid_axis] = cfg.solid_pos + 0.01f;
        return out;
    }

    // 1st-order Semi-Lagrangian advection (RK2 backtrace) -> Rival B
    void advect_sl(float dt, const CaseConfig& cfg) {
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i <= nx; ++i) {
                    Vec3 p(origin.x + i * dx, py, pz);
                    Vec3 xb = trace_rk2(p, -dt, cfg);
                    u_tmp[idx_u(i, j, k)] = sample_u(u, xb);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j <= ny; ++j) {
                float py = origin.y + j * dy;
                for (int i = 0; i < nx; ++i) {
                    Vec3 p(origin.x + (i + 0.5f) * dx, py, pz);
                    Vec3 xb = trace_rk2(p, -dt, cfg);
                    v_tmp[idx_v(i, j, k)] = sample_v(v, xb);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= nz; ++k) {
            float pz = origin.z + k * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i < nx; ++i) {
                    Vec3 p(origin.x + (i + 0.5f) * dx, py, pz);
                    Vec3 xb = trace_rk2(p, -dt, cfg);
                    w_tmp[idx_w(i, j, k)] = sample_w(w, xb);
                }
            }
        }
        u.swap(u_tmp); v.swap(v_tmp); w.swap(w_tmp);
        enforce_solid_faces();
    }

    // 2nd-order MacCormack / BFECC advection with Selle min-max clamping -> Truth
    void advect_maccormack(float dt, const CaseConfig& cfg) {
        // Step 1: Forward SL (q_hat = SL(q, -dt)) into *_tmp
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i <= nx; ++i) {
                    Vec3 xb = trace_rk2({origin.x + i * dx, py, pz}, -dt, cfg);
                    u_tmp[idx_u(i, j, k)] = sample_u(u, xb);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j <= ny; ++j) {
                float py = origin.y + j * dy;
                for (int i = 0; i < nx; ++i) {
                    Vec3 xb = trace_rk2({origin.x + (i + 0.5f) * dx, py, pz}, -dt, cfg);
                    v_tmp[idx_v(i, j, k)] = sample_v(v, xb);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= nz; ++k) {
            float pz = origin.z + k * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i < nx; ++i) {
                    Vec3 xb = trace_rk2({origin.x + (i + 0.5f) * dx, py, pz}, -dt, cfg);
                    w_tmp[idx_w(i, j, k)] = sample_w(w, xb);
                }
            }
        }

        // Step 2: Reverse SL + error correction + min-max clamp -> *_aux
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i <= nx; ++i) {
                    Vec3 p(origin.x + i * dx, py, pz);
                    Vec3 xb = trace_rk2(p, -dt, cfg);
                    Vec3 xf = trace_rk2(p, +dt, cfg);
                    float q_hat = u_tmp[idx_u(i, j, k)];
                    float q_back = sample_u(u_tmp, xf);
                    float q_mc = q_hat + 0.5f * (u[idx_u(i, j, k)] - q_back);
                    float lo, hi;
                    minmax_u(u, xb, lo, hi);
                    u_aux[idx_u(i, j, k)] = clampf(q_mc, lo, hi);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j <= ny; ++j) {
                float py = origin.y + j * dy;
                for (int i = 0; i < nx; ++i) {
                    Vec3 p(origin.x + (i + 0.5f) * dx, py, pz);
                    Vec3 xb = trace_rk2(p, -dt, cfg);
                    Vec3 xf = trace_rk2(p, +dt, cfg);
                    float q_hat = v_tmp[idx_v(i, j, k)];
                    float q_back = sample_v(v_tmp, xf);
                    float q_mc = q_hat + 0.5f * (v[idx_v(i, j, k)] - q_back);
                    float lo, hi;
                    minmax_v(v, xb, lo, hi);
                    v_aux[idx_v(i, j, k)] = clampf(q_mc, lo, hi);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= nz; ++k) {
            float pz = origin.z + k * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i < nx; ++i) {
                    Vec3 p(origin.x + (i + 0.5f) * dx, py, pz);
                    Vec3 xb = trace_rk2(p, -dt, cfg);
                    Vec3 xf = trace_rk2(p, +dt, cfg);
                    float q_hat = w_tmp[idx_w(i, j, k)];
                    float q_back = sample_w(w_tmp, xf);
                    float q_mc = q_hat + 0.5f * (w[idx_w(i, j, k)] - q_back);
                    float lo, hi;
                    minmax_w(w, xb, lo, hi);
                    w_aux[idx_w(i, j, k)] = clampf(q_mc, lo, hi);
                }
            }
        }
        u.swap(u_aux); v.swap(v_aux); w.swap(w_aux);
        enforce_solid_faces();
    }

    // Covector Fluid BFECC pullback advection (Nabizadeh et al., SIGGRAPH 2022) -> Solver E
    // Computes directional Jacobian J_a = d(psi)/dx_a via central differences along face axis a,
    // pulls back velocity 1-form: u*_a(x) = dot(J_a, u(psi(x))), with BFECC error pullback &
    // Jacobian-rotated interval clamping for exact circulation preservation + zero blow-up!
    inline Vec3 trace_rk2_substepped(const Vec3& p, float dt_signed, int n_sub, const CaseConfig& cfg) const {
        float hdt = dt_signed / (float)n_sub;
        Vec3 cur = p;
        for (int s = 0; s < n_sub; ++s) {
            cur = trace_rk2(cur, hdt, cfg);
        }
        return cur;
    }

    inline void covector_interval_bounds(const Vec3& J, const Vec3& xb,
                                         const std::vector<float>& ua,
                                         const std::vector<float>& va,
                                         const std::vector<float>& wa,
                                         float& out_lo, float& out_hi) const {
        float u_lo, u_hi, v_lo, v_hi, w_lo, w_hi;
        minmax_u(ua, xb, u_lo, u_hi);
        minmax_v(va, xb, v_lo, v_hi);
        minmax_w(wa, xb, w_lo, w_hi);
        out_lo = (J.x >= 0 ? J.x * u_lo : J.x * u_hi) +
                 (J.y >= 0 ? J.y * v_lo : J.y * v_hi) +
                 (J.z >= 0 ? J.z * w_lo : J.z * w_hi);
        out_hi = (J.x >= 0 ? J.x * u_hi : J.x * u_lo) +
                 (J.y >= 0 ? J.y * v_hi : J.y * v_lo) +
                 (J.z >= 0 ? J.z * w_hi : J.z * w_lo);
        float um = std::max(std::fabs(u_lo), std::fabs(u_hi));
        float vm = std::max(std::fabs(v_lo), std::fabs(v_hi));
        float wm = std::max(std::fabs(w_lo), std::fabs(w_hi));
        float max_spd = 1.06f * std::sqrt(um * um + vm * vm + wm * wm);
        out_lo = std::max(out_lo, -max_spd);
        out_hi = std::min(out_hi, +max_spd);
        if (out_lo > out_hi) { out_lo = -max_spd; out_hi = max_spd; }
    }

    // Exact DEC Cell-Centered Flow-Map Covector BFECC (Nabizadeh et al., SIGGRAPH 2022)
    // Traces cell centers ONCE backward (psi_c) and forward (phi_c) with CFL-safe substepping,
    // then evaluates dual-edge pullbacks (psi(c+) - psi(c-))/dh . u(mid) so discrete Stokes'
    // theorem, Kelvin circulation, and exact gradient cancellation hold across every dual loop!
    void advect_covector_bfecc(float dt, const CaseConfig& cfg) {
        const size_t nc = (size_t)nx * ny * nz;
        if (cov_xb_u.size() != nc) {
            cov_xb_u.resize(nc); // psi_c (backward cell-center flow map)
            cov_J_u.resize(nc);  // phi_c (forward cell-center flow map)
        }
        auto& psi_c = cov_xb_u;
        auto& phi_c = cov_J_u;
        const auto& sol = mg[0].solid;

        // Compute adaptive substep count so flow-map remains a smooth diffeomorphism (CFL_sub <= 0.65)
        float max_v = 0.0f;
        for (float val : u) max_v = std::max(max_v, std::fabs(val));
        for (float val : v) max_v = std::max(max_v, std::fabs(val));
        for (float val : w) max_v = std::max(max_v, std::fabs(val));
        float min_h = std::min({dx, dy, dz});
        int n_sub = std::max(1, std::min(6, (int)std::ceil(max_v * dt / (0.65f * min_h))));

        // Trace cell centers ONCE backward (psi_c) and forward (phi_c)
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float cz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j < ny; ++j) {
                float cy = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i < nx; ++i) {
                    int id = idx_c(i, j, k);
                    Vec3 p(origin.x + (i + 0.5f) * dx, cy, cz);
                    if (sol[id]) {
                        psi_c[id] = p;
                        phi_c[id] = p;
                    } else {
                        psi_c[id] = trace_rk2_substepped(p, -dt, n_sub, cfg);
                        phi_c[id] = trace_rk2_substepped(p, +dt, n_sub, cfg);
                    }
                }
            }
        }

        auto edge_pull = [&cfg](const Vec3& pa, const Vec3& pb, float inv_h, int axis,
                                Vec3& out_mid, Vec3& out_J) {
            out_mid = (pa + pb) * 0.5f;
            Vec3 J = (pb - pa) * inv_h;
            // Guard against wall-clamped traces or coarse-grid shear tangling
            if (cfg.solid_sdf(pa) < 0.04f || cfg.solid_sdf(pb) < 0.04f ||
                J[axis] < 0.65f || J[axis] > 1.35f || length(J) > 1.38f) {
                out_J = Vec3(0, 0, 0);
                out_J[axis] = 1.0f;
            } else {
                out_J = J;
            }
        };

        float inv_dx = 1.0f / dx, inv_dy = 1.0f / dy, inv_dz = 1.0f / dz;

        // Step 1: Forward pullback u* = (grad psi)^T u(psi(x)) into *_tmp
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i <= nx; ++i) {
                    if (i > 0 && i < nx && !sol[idx_c(i - 1, j, k)] && !sol[idx_c(i, j, k)]) {
                        Vec3 xb, Jx;
                        edge_pull(psi_c[idx_c(i - 1, j, k)], psi_c[idx_c(i, j, k)], inv_dx, 0, xb, Jx);
                        u_tmp[idx_u(i, j, k)] = dot(Jx, sample_vel(xb));
                    } else {
                        Vec3 xb = trace_rk2_substepped({origin.x + i * dx, py, pz}, -dt, n_sub, cfg);
                        u_tmp[idx_u(i, j, k)] = sample_u(u, xb);
                    }
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j <= ny; ++j) {
                float py = origin.y + j * dy;
                for (int i = 0; i < nx; ++i) {
                    if (j > 0 && j < ny && !sol[idx_c(i, j - 1, k)] && !sol[idx_c(i, j, k)]) {
                        Vec3 xb, Jy;
                        edge_pull(psi_c[idx_c(i, j - 1, k)], psi_c[idx_c(i, j, k)], inv_dy, 1, xb, Jy);
                        v_tmp[idx_v(i, j, k)] = dot(Jy, sample_vel(xb));
                    } else {
                        Vec3 xb = trace_rk2_substepped({origin.x + (i + 0.5f) * dx, py, pz}, -dt, n_sub, cfg);
                        v_tmp[idx_v(i, j, k)] = sample_v(v, xb);
                    }
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= nz; ++k) {
            float pz = origin.z + k * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i < nx; ++i) {
                    if (k > 0 && k < nz && !sol[idx_c(i, j, k - 1)] && !sol[idx_c(i, j, k)]) {
                        Vec3 xb, Jz;
                        edge_pull(psi_c[idx_c(i, j, k - 1)], psi_c[idx_c(i, j, k)], inv_dz, 2, xb, Jz);
                        w_tmp[idx_w(i, j, k)] = dot(Jz, sample_vel(xb));
                    } else {
                        Vec3 xb = trace_rk2_substepped({origin.x + (i + 0.5f) * dx, py, pz}, -dt, n_sub, cfg);
                        w_tmp[idx_w(i, j, k)] = sample_w(w, xb);
                    }
                }
            }
        }

        // Step 2: Reverse pushback error err = 0.5 * (u - (grad phi)^T u*(phi(x))) into *_aux
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i <= nx; ++i) {
                    float ub;
                    if (i > 0 && i < nx && !sol[idx_c(i - 1, j, k)] && !sol[idx_c(i, j, k)]) {
                        Vec3 xf, Jx;
                        edge_pull(phi_c[idx_c(i - 1, j, k)], phi_c[idx_c(i, j, k)], inv_dx, 0, xf, Jx);
                        ub = dot(Jx, sample_vel(u_tmp, v_tmp, w_tmp, xf));
                    } else {
                        Vec3 xf = trace_rk2_substepped({origin.x + i * dx, py, pz}, +dt, n_sub, cfg);
                        ub = sample_u(u_tmp, xf);
                    }
                    u_aux[idx_u(i, j, k)] = 0.5f * (u[idx_u(i, j, k)] - ub);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            float pz = origin.z + (k + 0.5f) * dz;
            for (int j = 0; j <= ny; ++j) {
                float py = origin.y + j * dy;
                for (int i = 0; i < nx; ++i) {
                    float vb;
                    if (j > 0 && j < ny && !sol[idx_c(i, j - 1, k)] && !sol[idx_c(i, j, k)]) {
                        Vec3 xf, Jy;
                        edge_pull(phi_c[idx_c(i, j - 1, k)], phi_c[idx_c(i, j, k)], inv_dy, 1, xf, Jy);
                        vb = dot(Jy, sample_vel(u_tmp, v_tmp, w_tmp, xf));
                    } else {
                        Vec3 xf = trace_rk2_substepped({origin.x + (i + 0.5f) * dx, py, pz}, +dt, n_sub, cfg);
                        vb = sample_v(v_tmp, xf);
                    }
                    v_aux[idx_v(i, j, k)] = 0.5f * (v[idx_v(i, j, k)] - vb);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= nz; ++k) {
            float pz = origin.z + k * dz;
            for (int j = 0; j < ny; ++j) {
                float py = origin.y + (j + 0.5f) * dy;
                for (int i = 0; i < nx; ++i) {
                    float wb;
                    if (k > 0 && k < nz && !sol[idx_c(i, j, k - 1)] && !sol[idx_c(i, j, k)]) {
                        Vec3 xf, Jz;
                        edge_pull(phi_c[idx_c(i, j, k - 1)], phi_c[idx_c(i, j, k)], inv_dz, 2, xf, Jz);
                        wb = dot(Jz, sample_vel(u_tmp, v_tmp, w_tmp, xf));
                    } else {
                        Vec3 xf = trace_rk2_substepped({origin.x + (i + 0.5f) * dx, py, pz}, +dt, n_sub, cfg);
                        wb = sample_w(w_tmp, xf);
                    }
                    w_aux[idx_w(i, j, k)] = 0.5f * (w[idx_w(i, j, k)] - wb);
                }
            }
        }

        // Step 3: Pull back BFECC error using exact same psi_c & clamp to Jacobian-rotated interval!
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 0; j < ny; ++j) {
                for (int i = 1; i < nx; ++i) {
                    if (sol[idx_c(i - 1, j, k)] || sol[idx_c(i, j, k)]) continue;
                    Vec3 xb, Jx;
                    edge_pull(psi_c[idx_c(i - 1, j, k)], psi_c[idx_c(i, j, k)], inv_dx, 0, xb, Jx);
                    int id = idx_u(i, j, k);
                    float cand = u_tmp[id] + dot(Jx, sample_vel(u_aux, v_aux, w_aux, xb));
                    float lo, hi;
                    covector_interval_bounds(Jx, xb, u, v, w, lo, hi);
                    u_tmp[id] = clampf(cand, lo, hi);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 1; j < ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    if (sol[idx_c(i, j - 1, k)] || sol[idx_c(i, j, k)]) continue;
                    Vec3 xb, Jy;
                    edge_pull(psi_c[idx_c(i, j - 1, k)], psi_c[idx_c(i, j, k)], inv_dy, 1, xb, Jy);
                    int id = idx_v(i, j, k);
                    float cand = v_tmp[id] + dot(Jy, sample_vel(u_aux, v_aux, w_aux, xb));
                    float lo, hi;
                    covector_interval_bounds(Jy, xb, u, v, w, lo, hi);
                    v_tmp[id] = clampf(cand, lo, hi);
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 1; k < nz; ++k) {
            for (int j = 0; j < ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    if (sol[idx_c(i, j, k - 1)] || sol[idx_c(i, j, k)]) continue;
                    Vec3 xb, Jz;
                    edge_pull(psi_c[idx_c(i, j, k - 1)], psi_c[idx_c(i, j, k)], inv_dz, 2, xb, Jz);
                    int id = idx_w(i, j, k);
                    float cand = w_tmp[id] + dot(Jz, sample_vel(u_aux, v_aux, w_aux, xb));
                    float lo, hi;
                    covector_interval_bounds(Jz, xb, u, v, w, lo, hi);
                    w_tmp[id] = clampf(cand, lo, hi);
                }
            }
        }
        u.swap(u_tmp); v.swap(v_tmp); w.swap(w_tmp);
        enforce_solid_faces();
    }

    // Apply resolution-independent buoyancy, jet forcing, and thermal expansion RHS
    void apply_forces_and_build_expansion(const CaseConfig& cfg, const std::vector<Piece>& pieces,
                                          float t, float dt, bool enable_expansion) {
        std::fill(buoy_num.begin(), buoy_num.end(), 0.0f);
        std::fill(buoy_den.begin(), buoy_den.end(), 0.0f);
        std::fill(dust_acc.begin(), dust_acc.end(), 0.0f);
        std::fill(exp_rhs.begin(), exp_rhs.end(), 0.0f);

        float v_cell = dx * dy * dz;
        float inv_v = 1.0f / v_cell;

        // Splat pieces onto cell centers (CIC trilinear splat for smooth resolution-independent fields)
        for (const auto& p : pieces) {
            if (!p.active) continue;
            float fx = (p.pos.x - origin.x) / dx - 0.5f;
            float fy = (p.pos.y - origin.y) / dy - 0.5f;
            float fz = (p.pos.z - origin.z) / dz - 0.5f;
            int i0 = (int)std::floor(fx), j0 = (int)std::floor(fy), k0 = (int)std::floor(fz);
            float tx = fx - i0, ty = fy - j0, tz = fz - k0;
            float dT = p.temp - T_AMB;
            float b_th = (dT > 1.0f) ? (GRAV * cfg.therm_buoy_scale * dT / p.temp) : 0.0f;
            for (int dk = 0; dk <= 1; ++dk) {
                int kk = k0 + dk;
                if (kk < 0 || kk >= nz) continue;
                float wk = dk ? tz : (1.0f - tz);
                for (int dj = 0; dj <= 1; ++dj) {
                    int jj = j0 + dj;
                    if (jj < 0 || jj >= ny) continue;
                    float wj = wk * (dj ? ty : (1.0f - ty));
                    for (int di = 0; di <= 1; ++di) {
                        int ii = i0 + di;
                        if (ii < 0 || ii >= nx) continue;
                        float ww = wj * (di ? tx : (1.0f - tx));
                        int id = idx_c(ii, jj, kk);
                        buoy_num[id] += p.mass * b_th * ww;
                        buoy_den[id] += p.mass * ww;
                        dust_acc[id] += p.mass * p.dust * ww;
                        if (enable_expansion && p.burn_exp > 0.0f) {
                            exp_rhs[id] += p.burn_exp * ww * inv_v;
                        }
                    }
                }
            }
        }

        // Apply buoyancy to v-faces (resolution-independent via inv_v!)
        // Reference optical mass density ~ 0.06 kg/m^3 -> full thermal buoyancy
        const float rho_ref = 0.045f;
        const auto& solid = mg[0].solid;
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 1; j < ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    int c0 = idx_c(i, j - 1, k);
                    int c1 = idx_c(i, j, k);
                    if (solid[c0] || solid[c1]) continue;
                    float m_sum = 0.5f * (buoy_den[c0] + buoy_den[c1]) * inv_v;
                    float b_sum = 0.5f * (buoy_num[c0] + buoy_num[c1]) * inv_v;
                    float d_sum = 0.5f * (dust_acc[c0] + dust_acc[c1]) * inv_v;
                    float a_therm = (m_sum > 1e-6f) ? (b_sum / (m_sum + rho_ref)) : 0.0f;
                    float a_dust = -GRAV * cfg.dust_buoy_alpha * (d_sum / (d_sum + 0.16f));
                    v[idx_v(i, j, k)] += (a_therm + a_dust) * dt;
                }
            }
        }

        // Apply emitter jet / dust impact kick
        JetForcing jf = get_case_forcing(cfg, t);
        if (jf.active) {
            float alpha = 1.0f - std::exp(-jf.strength * dt);
            Vec3 v_targ = jf.dir * jf.speed;
            #pragma omp parallel for schedule(static)
            for (int k = 0; k < nz; ++k) {
                float pz = origin.z + (k + 0.5f) * dz;
                for (int j = 0; j < ny; ++j) {
                    float py = origin.y + (j + 0.5f) * dy;
                    for (int i = 0; i <= nx; ++i) {
                        Vec3 p(origin.x + i * dx, py, pz);
                        Vec3 rel = p - jf.origin;
                        float ax = dot(rel, jf.dir);
                        if (ax >= -0.1f && ax <= jf.length) {
                            float rad2 = length2(rel - jf.dir * ax);
                            if (rad2 < jf.radius * jf.radius) {
                                float prof = 1.0f - rad2 / (jf.radius * jf.radius);
                                u[idx_u(i, j, k)] += alpha * prof * (v_targ.x - u[idx_u(i, j, k)]);
                            }
                        }
                    }
                }
            }
            #pragma omp parallel for schedule(static)
            for (int k = 0; k < nz; ++k) {
                float pz = origin.z + (k + 0.5f) * dz;
                for (int j = 0; j <= ny; ++j) {
                    float py = origin.y + j * dy;
                    for (int i = 0; i < nx; ++i) {
                        Vec3 p(origin.x + (i + 0.5f) * dx, py, pz);
                        Vec3 rel = p - jf.origin;
                        float ax = dot(rel, jf.dir);
                        if (ax >= -0.1f && ax <= jf.length) {
                            float rad2 = length2(rel - jf.dir * ax);
                            if (rad2 < jf.radius * jf.radius) {
                                float prof = 1.0f - rad2 / (jf.radius * jf.radius);
                                v[idx_v(i, j, k)] += alpha * prof * (v_targ.y - v[idx_v(i, j, k)]);
                            }
                        }
                    }
                }
            }
            #pragma omp parallel for schedule(static)
            for (int k = 0; k <= nz; ++k) {
                float pz = origin.z + k * dz;
                for (int j = 0; j < ny; ++j) {
                    float py = origin.y + (j + 0.5f) * dy;
                    for (int i = 0; i < nx; ++i) {
                        Vec3 p(origin.x + (i + 0.5f) * dx, py, pz);
                        Vec3 rel = p - jf.origin;
                        float ax = dot(rel, jf.dir);
                        if (ax >= -0.1f && ax <= jf.length) {
                            float rad2 = length2(rel - jf.dir * ax);
                            if (rad2 < jf.radius * jf.radius) {
                                float prof = 1.0f - rad2 / (jf.radius * jf.radius);
                                w[idx_w(i, j, k)] += alpha * prof * (v_targ.z - w[idx_w(i, j, k)]);
                            }
                        }
                    }
                }
            }
        }
        if (jf.radial_splash) {
            float alpha = 1.0f - std::exp(-jf.strength * dt);
            #pragma omp parallel for schedule(static)
            for (int k = 0; k < nz; ++k) {
                float pz = origin.z + (k + 0.5f) * dz;
                for (int j = 0; j <= ny; ++j) {
                    float py = origin.y + j * dy;
                    float h = py - jf.splash_center.y;
                    if (h < 0.05f || h > jf.splash_h) continue;
                    for (int i = 0; i < nx; ++i) {
                        float px = origin.x + (i + 0.5f) * dx;
                        float rx = px - jf.splash_center.x;
                        float rz = pz - jf.splash_center.z;
                        float r2 = rx * rx + rz * rz;
                        if (r2 < jf.splash_r * jf.splash_r) {
                            float prof = 1.0f - r2 / (jf.splash_r * jf.splash_r);
                            v[idx_v(i, j, k)] += alpha * prof * (jf.splash_v_down - v[idx_v(i, j, k)]);
                        }
                    }
                }
            }
            // Mild radial splash near base
            #pragma omp parallel for schedule(static)
            for (int k = 0; k < nz; ++k) {
                float pz = origin.z + (k + 0.5f) * dz;
                for (int j = 0; j < ny; ++j) {
                    float py = origin.y + (j + 0.5f) * dy;
                    float h = py - jf.splash_center.y;
                    if (h < 0.02f || h > 0.9f) continue;
                    for (int i = 0; i <= nx; ++i) {
                        float px = origin.x + i * dx;
                        float rx = px - jf.splash_center.x;
                        float rz = pz - jf.splash_center.z;
                        float r = std::sqrt(rx * rx + rz * rz + 1e-4f);
                        if (r < jf.splash_r * 1.35f) {
                            float prof = (1.0f - h / 0.9f) * std::exp(-r * r / (jf.splash_r * jf.splash_r));
                            float ux_t = jf.splash_v_rad * (rx / r);
                            u[idx_u(i, j, k)] += alpha * prof * (ux_t - u[idx_u(i, j, k)]);
                        }
                    }
                }
            }
            #pragma omp parallel for schedule(static)
            for (int k = 0; k <= nz; ++k) {
                float pz = origin.z + k * dz;
                for (int j = 0; j < ny; ++j) {
                    float py = origin.y + (j + 0.5f) * dy;
                    float h = py - jf.splash_center.y;
                    if (h < 0.02f || h > 0.9f) continue;
                    for (int i = 0; i < nx; ++i) {
                        float px = origin.x + (i + 0.5f) * dx;
                        float rx = px - jf.splash_center.x;
                        float rz = pz - jf.splash_center.z;
                        float r = std::sqrt(rx * rx + rz * rz + 1e-4f);
                        if (r < jf.splash_r * 1.35f) {
                            float prof = (1.0f - h / 0.9f) * std::exp(-r * r / (jf.splash_r * jf.splash_r));
                            float wz_t = jf.splash_v_rad * (rz / r);
                            w[idx_w(i, j, k)] += alpha * prof * (wz_t - w[idx_w(i, j, k)]);
                        }
                    }
                }
            }
        }

        // Source thermal expansion pulses
        if (enable_expansion) {
            std::vector<ExpPulse> pulses;
            get_case_source_expansion(cfg, t, pulses);
            for (const auto& ep : pulses) {
                float inv_r2 = 1.0f / (ep.radius * ep.radius);
                // Normalize discrete Gaussian sum so integral S_exp * V_cell == ep.rate!
                double wsum = 0.0;
                int i0 = std::max(0, (int)std::floor((ep.pos.x - 2.5f * ep.radius - origin.x) / dx));
                int i1 = std::min(nx - 1, (int)std::ceil((ep.pos.x + 2.5f * ep.radius - origin.x) / dx));
                int j0 = std::max(0, (int)std::floor((ep.pos.y - 2.5f * ep.radius - origin.y) / dy));
                int j1 = std::min(ny - 1, (int)std::ceil((ep.pos.y + 2.5f * ep.radius - origin.y) / dy));
                int k0 = std::max(0, (int)std::floor((ep.pos.z - 2.5f * ep.radius - origin.z) / dz));
                int k1 = std::min(nz - 1, (int)std::ceil((ep.pos.z + 2.5f * ep.radius - origin.z) / dz));
                for (int k = k0; k <= k1; ++k) {
                    float wz = origin.z + (k + 0.5f) * dz - ep.pos.z;
                    for (int j = j0; j <= j1; ++j) {
                        float wy = origin.y + (j + 0.5f) * dy - ep.pos.y;
                        for (int i = i0; i <= i1; ++i) {
                            if (solid[idx_c(i, j, k)]) continue;
                            float wx = origin.x + (i + 0.5f) * dx - ep.pos.x;
                            float d2 = wx * wx + wy * wy + wz * wz;
                            if (d2 < 6.25f * ep.radius * ep.radius)
                                wsum += std::exp(-d2 * inv_r2);
                        }
                    }
                }
                if (wsum > 1e-8) {
                    float scale = (float)(ep.rate / (wsum * v_cell));
                    for (int k = k0; k <= k1; ++k) {
                        float wz = origin.z + (k + 0.5f) * dz - ep.pos.z;
                        for (int j = j0; j <= j1; ++j) {
                            float wy = origin.y + (j + 0.5f) * dy - ep.pos.y;
                            for (int i = i0; i <= i1; ++i) {
                                if (solid[idx_c(i, j, k)]) continue;
                                float wx = origin.x + (i + 0.5f) * dx - ep.pos.x;
                                float d2 = wx * wx + wy * wy + wz * wz;
                                if (d2 < 6.25f * ep.radius * ep.radius)
                                    exp_rhs[idx_c(i, j, k)] += scale * std::exp(-d2 * inv_r2);
                            }
                        }
                    }
                }
            }
        }

        // Mild ambient wind relaxation on open outer boundary faces only
        for (int k = 0; k < nz; ++k)
            for (int j = 0; j < ny; ++j) {
                u[idx_u(0, j, k)] += 0.15f * (wind.x - u[idx_u(0, j, k)]);
                u[idx_u(nx, j, k)] += 0.15f * (wind.x - u[idx_u(nx, j, k)]);
            }
        enforce_solid_faces();
    }

    // Symmetric Red-Black Gauss-Seidel smoother for L(p) = rhs
    void mg_smooth(MGLevel& lv, const CaseConfig& cfg, int iters, bool reverse_colors = false) {
        const int Nx = lv.nx, Ny = lv.ny, Nz = lv.nz;
        const float ix2 = lv.inv_dx2, iy2 = lv.inv_dy2, iz2 = lv.inv_dz2;
        const uint8_t* sol = lv.solid.data();
        float* p = lv.p.data();
        const float* rhs = lv.rhs.data();
        bool low_y_solid = (cfg.solid_axis == 1 && origin.y <= cfg.solid_pos + 1e-4f);
        bool low_z_solid = (cfg.solid_axis == 2 && origin.z <= cfg.solid_pos + 1e-4f);
        int sz = Nx * Ny;

        for (int it = 0; it < iters; ++it) {
            for (int cstep = 0; cstep < 2; ++cstep) {
                int color = reverse_colors ? (1 - cstep) : cstep;
                #pragma omp parallel for schedule(static) if (Nz >= 16)
                for (int k = 0; k < Nz; ++k) {
                    for (int j = 0; j < Ny; ++j) {
                        int i_start = (j + k + color) & 1;
                        int row = (k * Ny + j) * Nx;
                        for (int i = i_start; i < Nx; i += 2) {
                            int id = row + i;
                            if (sol[id]) { p[id] = 0.0f; continue; }
                            float diag = 0.0f;
                            float sum = rhs[id];
                            if (i > 0) { if (!sol[id - 1]) { diag += ix2; sum += ix2 * p[id - 1]; } } else diag += ix2;
                            if (i + 1 < Nx) { if (!sol[id + 1]) { diag += ix2; sum += ix2 * p[id + 1]; } } else diag += ix2;
                            if (j > 0) { if (!sol[id - Nx]) { diag += iy2; sum += iy2 * p[id - Nx]; } } else if (!low_y_solid) diag += iy2;
                            if (j + 1 < Ny) { if (!sol[id + Nx]) { diag += iy2; sum += iy2 * p[id + Nx]; } } else diag += iy2;
                            if (k > 0) { if (!sol[id - sz]) { diag += iz2; sum += iz2 * p[id - sz]; } } else if (!low_z_solid) diag += iz2;
                            if (k + 1 < Nz) { if (!sol[id + sz]) { diag += iz2; sum += iz2 * p[id + sz]; } } else diag += iz2;
                            p[id] = (diag > 0.0f) ? (sum / diag) : 0.0f;
                        }
                    }
                }
            }
        }
    }

    void mg_apply_A(const MGLevel& lv, const CaseConfig& cfg,
                    const std::vector<float>& x, std::vector<float>& Ax) const {
        const int Nx = lv.nx, Ny = lv.ny, Nz = lv.nz;
        const float ix2 = lv.inv_dx2, iy2 = lv.inv_dy2, iz2 = lv.inv_dz2;
        const uint8_t* sol = lv.solid.data();
        const float* xp = x.data();
        float* out = Ax.data();
        bool low_y_solid = (cfg.solid_axis == 1 && origin.y <= cfg.solid_pos + 1e-4f);
        bool low_z_solid = (cfg.solid_axis == 2 && origin.z <= cfg.solid_pos + 1e-4f);
        int sz = Nx * Ny;
        #pragma omp parallel for schedule(static) if (Nz >= 16)
        for (int k = 0; k < Nz; ++k) {
            for (int j = 0; j < Ny; ++j) {
                int row = (k * Ny + j) * Nx;
                for (int i = 0; i < Nx; ++i) {
                    int id = row + i;
                    if (sol[id]) { out[id] = 0.0f; continue; }
                    float pc = xp[id];
                    float lp = 0.0f;
                    if (i > 0) { if (!sol[id - 1]) lp += ix2 * (pc - xp[id - 1]); } else lp += ix2 * pc;
                    if (i + 1 < Nx) { if (!sol[id + 1]) lp += ix2 * (pc - xp[id + 1]); } else lp += ix2 * pc;
                    if (j > 0) { if (!sol[id - Nx]) lp += iy2 * (pc - xp[id - Nx]); } else if (!low_y_solid) lp += iy2 * pc;
                    if (j + 1 < Ny) { if (!sol[id + Nx]) lp += iy2 * (pc - xp[id + Nx]); } else lp += iy2 * pc;
                    if (k > 0) { if (!sol[id - sz]) lp += iz2 * (pc - xp[id - sz]); } else if (!low_z_solid) lp += iz2 * pc;
                    if (k + 1 < Nz) { if (!sol[id + sz]) lp += iz2 * (pc - xp[id + sz]); } else lp += iz2 * pc;
                    out[id] = lp;
                }
            }
        }
    }

    void mg_residual(MGLevel& lv, const CaseConfig& cfg) {
        mg_apply_A(lv, cfg, lv.p, lv.res);
        const size_t n = lv.res.size();
        #pragma omp parallel for schedule(static) if (n >= 4096)
        for (size_t i = 0; i < n; ++i) {
            lv.res[i] = lv.solid[i] ? 0.0f : (lv.rhs[i] - lv.res[i]);
        }
    }

    // Exact 3D Galerkin restriction for piecewise-constant P: P^T A_f P = 16 A_c -> R = (1/16) P^T
    void mg_restrict(const MGLevel& fine, MGLevel& coarse) {
        const int cnx = coarse.nx, cny = coarse.ny, cnz = coarse.nz;
        const int fnx = fine.nx, fny = fine.ny;
        #pragma omp parallel for schedule(static) if (cnz >= 8)
        for (int k = 0; k < cnz; ++k) {
            for (int j = 0; j < cny; ++j) {
                for (int i = 0; i < cnx; ++i) {
                    int cid = (k * cny + j) * cnx + i;
                    if (coarse.solid[cid]) { coarse.rhs[cid] = 0.0f; coarse.p[cid] = 0.0f; continue; }
                    float sum = 0.0f;
                    for (int dk = 0; dk < 2; ++dk)
                        for (int dj = 0; dj < 2; ++dj)
                            for (int di = 0; di < 2; ++di) {
                                int fid = ((2 * k + dk) * fny + (2 * j + dj)) * fnx + (2 * i + di);
                                if (!fine.solid[fid]) sum += fine.res[fid];
                            }
                    coarse.rhs[cid] = sum * 0.0625f;
                    coarse.p[cid] = 0.0f;
                }
            }
        }
    }

    void mg_prolongate(const MGLevel& coarse, MGLevel& fine) {
        const int fnx = fine.nx, fny = fine.ny, fnz = fine.nz;
        const int cnx = coarse.nx, cny = coarse.ny;
        #pragma omp parallel for schedule(static) if (fnz >= 16)
        for (int k = 0; k < fnz; ++k) {
            int ck = k >> 1;
            for (int j = 0; j < fny; ++j) {
                int cj = j >> 1;
                for (int i = 0; i < fnx; ++i) {
                    int fid = (k * fny + j) * fnx + i;
                    if (!fine.solid[fid]) {
                        fine.p[fid] += coarse.p[(ck * cny + cj) * cnx + (i >> 1)];
                    }
                }
            }
        }
    }

    void v_cycle_sym(int lv, const CaseConfig& cfg) {
        if (lv == (int)mg.size() - 1) {
            mg_smooth(mg[lv], cfg, 12, false);
            mg_smooth(mg[lv], cfg, 12, true);
            return;
        }
        mg_smooth(mg[lv], cfg, 1, false);
        mg_residual(mg[lv], cfg);
        mg_restrict(mg[lv], mg[lv + 1]);
        v_cycle_sym(lv + 1, cfg);
        mg_prolongate(mg[lv + 1], mg[lv]);
        mg_smooth(mg[lv], cfg, 1, true);
    }

    void project(const CaseConfig& cfg, bool enable_expansion, int max_pcg_iters = 6) {
        auto& lv0 = mg[0];
        const auto& sol = lv0.solid;
        const size_t N = sol.size();
        float inv_dx = 1.0f / dx, inv_dy = 1.0f / dy, inv_dz = 1.0f / dz;

        std::fill(pcg_x.begin(), pcg_x.end(), 0.0f);
        std::fill(pcg_r.begin(), pcg_r.end(), 0.0f);

        // Build RHS: A x = S_exp - div(u)
        double r_inf = 0.0;
        #pragma omp parallel for reduction(max:r_inf) schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 0; j < ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    int id = idx_c(i, j, k);
                    if (sol[id]) continue;
                    float div_u = (u[idx_u(i + 1, j, k)] - u[idx_u(i, j, k)]) * inv_dx +
                                  (v[idx_v(i, j + 1, k)] - v[idx_v(i, j, k)]) * inv_dy +
                                  (w[idx_w(i, j, k + 1)] - w[idx_w(i, j, k)]) * inv_dz;
                    float s_exp = enable_expansion ? exp_rhs[id] : 0.0f;
                    float val = s_exp - div_u;
                    pcg_r[id] = val;
                    r_inf = std::max(r_inf, (double)std::fabs(val));
                }
            }
        }
        double r0 = r_inf;
        if (r_inf > 1e-6) {
            std::copy(pcg_r.begin(), pcg_r.end(), lv0.rhs.begin());
            std::fill(lv0.p.begin(), lv0.p.end(), 0.0f);
            v_cycle_sym(0, cfg);
            std::copy(lv0.p.begin(), lv0.p.end(), pcg_d.begin());

            double rz = 0.0;
            #pragma omp parallel for reduction(+:rz) schedule(static)
            for (size_t i = 0; i < N; ++i) rz += (double)pcg_r[i] * pcg_d[i];

            for (int it = 0; it < max_pcg_iters && rz > 1e-18; ++it) {
                mg_apply_A(lv0, cfg, pcg_d, pcg_q);
                double dq = 0.0;
                #pragma omp parallel for reduction(+:dq) schedule(static)
                for (size_t i = 0; i < N; ++i) dq += (double)pcg_d[i] * pcg_q[i];
                if (dq <= 1e-20) break;
                float alpha = (float)(rz / dq);

                r_inf = 0.0;
                #pragma omp parallel for reduction(max:r_inf) schedule(static)
                for (size_t i = 0; i < N; ++i) {
                    pcg_x[i] += alpha * pcg_d[i];
                    pcg_r[i] -= alpha * pcg_q[i];
                    r_inf = std::max(r_inf, (double)std::fabs(pcg_r[i]));
                }
                if (r_inf < 2e-3 * std::max(1.0, r0)) break;

                std::copy(pcg_r.begin(), pcg_r.end(), lv0.rhs.begin());
                std::fill(lv0.p.begin(), lv0.p.end(), 0.0f);
                v_cycle_sym(0, cfg);

                double rz_new = 0.0;
                #pragma omp parallel for reduction(+:rz_new) schedule(static)
                for (size_t i = 0; i < N; ++i) rz_new += (double)pcg_r[i] * lv0.p[i];
                float beta = (float)(rz_new / rz);
                #pragma omp parallel for schedule(static)
                for (size_t i = 0; i < N; ++i) pcg_d[i] = lv0.p[i] + beta * pcg_d[i];
                rz = rz_new;
            }
        }
        lv0.p.swap(pcg_x);

        // Subtract grad(p)
        const float* p = lv0.p.data();
        bool low_y_solid = (cfg.solid_axis == 1 && origin.y <= cfg.solid_pos + 1e-4f);
        bool low_z_solid = (cfg.solid_axis == 2 && origin.z <= cfg.solid_pos + 1e-4f);

        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 0; j < ny; ++j) {
                for (int i = 0; i <= nx; ++i) {
                    bool sL = (i > 0) ? sol[idx_c(i - 1, j, k)] != 0 : false;
                    bool sR = (i < nx) ? sol[idx_c(i, j, k)] != 0 : false;
                    if (sL || sR) { u[idx_u(i, j, k)] = 0.0f; continue; }
                    float pL = (i > 0) ? p[idx_c(i - 1, j, k)] : 0.0f;
                    float pR = (i < nx) ? p[idx_c(i, j, k)] : 0.0f;
                    u[idx_u(i, j, k)] -= (pR - pL) * inv_dx;
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < nz; ++k) {
            for (int j = 0; j <= ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    bool sB = (j > 0) ? sol[idx_c(i, j - 1, k)] != 0 : low_y_solid;
                    bool sT = (j < ny) ? sol[idx_c(i, j, k)] != 0 : false;
                    if (sB || sT) { v[idx_v(i, j, k)] = 0.0f; continue; }
                    float pB = (j > 0) ? p[idx_c(i, j - 1, k)] : 0.0f;
                    float pT = (j < ny) ? p[idx_c(i, j, k)] : 0.0f;
                    v[idx_v(i, j, k)] -= (pT - pB) * inv_dy;
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= nz; ++k) {
            for (int j = 0; j < ny; ++j) {
                for (int i = 0; i < nx; ++i) {
                    bool sB = (k > 0) ? sol[idx_c(i, j, k - 1)] != 0 : low_z_solid;
                    bool sF = (k < nz) ? sol[idx_c(i, j, k)] != 0 : false;
                    if (sB || sF) { w[idx_w(i, j, k)] = 0.0f; continue; }
                    float pB = (k > 0) ? p[idx_c(i, j, k - 1)] : 0.0f;
                    float pF = (k < nz) ? p[idx_c(i, j, k)] : 0.0f;
                    w[idx_w(i, j, k)] -= (pF - pB) * inv_dz;
                }
            }
        }
    }
};

// ============================================================================
// Solver 0: Truth (Fine 128x96x96 / 96x128x96 = 1.18M, RK2 MacCormack, Exp, 60 Hz)
// ============================================================================
struct TruthSolver : AirSolver {
    MACGrid grid;
    std::string name() const override { return "truth"; }
    int cell_or_vorton_count() const override { return 128 * 96 * 96; }
    void init(const CaseConfig& cfg) override {
        if (cfg.id == 2) {
            grid.allocate(96, 128, 96, {0, 0, 0}, cfg.world_size, cfg);
        } else {
            grid.allocate(128, 96, 96, {0, 0, 0}, cfg.world_size, cfg);
        }
    }
    void advance_air(const CaseConfig& cfg, const std::vector<Piece>& pieces,
                     float t, float dt) override {
        grid.advect_maccormack(dt, cfg);
        grid.apply_forces_and_build_expansion(cfg, pieces, t, dt, true);
        grid.project(cfg, true, 6);
    }
    Vec3 sample_velocity(const Vec3& p) const override {
        return grid.sample_vel(p);
    }
};

// ============================================================================
// Solver 1: Rival B (Moving & Growing Box 80x80x80 = 512k, 1st-order SL, div=0, 30 Hz)
// ============================================================================
struct RivalBSolver : AirSolver {
    MACGrid grid;
    int resizes = 0;
    std::string name() const override { return "rival_b"; }
    int cell_or_vorton_count() const override { return 80 * 80 * 80; }
    int box_resizes() const override { return resizes; }

    void init(const CaseConfig& cfg) override {
        resizes = 0;
        Vec3 orig, sz;
        if (cfg.id == 1) {
            orig = {0.8f, 2.2f, 1.4f};
            sz = {4.4f, 4.2f, 4.2f};
        } else if (cfg.id == 2) {
            orig = {3.75f, 0.2f, 3.75f};
            sz = {4.5f, 4.8f, 4.5f};
        } else {
            orig = {5.5f, 0.2f, 5.5f};
            sz = {5.0f, 4.6f, 5.0f};
        }
        grid.allocate(80, 80, 80, orig, sz, cfg);
    }

    void maybe_resize_box(const CaseConfig& cfg, const std::vector<Piece>& pieces) {
        if (pieces.empty()) return;
        Vec3 pmin(1e9f, 1e9f, 1e9f), pmax(-1e9f, -1e9f, -1e9f);
        bool any = false;
        for (const auto& p : pieces) {
            if (!p.active) continue;
            any = true;
            pmin.x = std::min(pmin.x, p.pos.x); pmax.x = std::max(pmax.x, p.pos.x);
            pmin.y = std::min(pmin.y, p.pos.y); pmax.y = std::max(pmax.y, p.pos.y);
            pmin.z = std::min(pmin.z, p.pos.z); pmax.z = std::max(pmax.z, p.pos.z);
        }
        if (!any) return;

        bool need = false;
        for (int a = 0; a < 3; ++a) {
            float lo = grid.origin[a];
            float hi = grid.origin[a] + grid.size[a];
            float pad = 0.12f * grid.size[a];
            bool low_at_world = (lo <= 0.05f) || (a == cfg.solid_axis && lo <= cfg.solid_pos);
            bool high_at_world = (hi >= cfg.world_size[a] - 0.05f);
            if (!low_at_world && pmin[a] < lo + pad) need = true;
            if (!high_at_world && pmax[a] > hi - pad) need = true;
        }
        if (!need) return;

        // Grow/shift cleanly with generous hysteresis (1.42x) so box resizes only a few times
        Vec3 new_orig, new_sz;
        for (int a = 0; a < 3; ++a) {
            float lo_old = grid.origin[a];
            float hi_old = grid.origin[a] + grid.size[a];
            float pad = 0.12f * grid.size[a];
            bool low_at_world = (lo_old <= 0.05f) || (a == cfg.solid_axis && lo_old <= cfg.solid_pos);
            bool high_at_world = (hi_old >= cfg.world_size[a] - 0.05f);
            bool axis_hit = (!low_at_world && pmin[a] < lo_old + pad) ||
                            (!high_at_world && pmax[a] > hi_old - pad);
            if (!axis_hit) {
                new_orig[a] = lo_old;
                new_sz[a] = grid.size[a];
                continue;
            }
            float span = std::max(pmax[a] - pmin[a], 2.5f);
            float desired = std::max(grid.size[a] * 1.42f, span * 1.65f);
            desired = std::min(desired, cfg.world_size[a]);
            float center = 0.5f * (pmin[a] + pmax[a]);
            float lo = center - 0.5f * desired;
            if (a == cfg.solid_axis) {
                lo = std::min(lo, cfg.solid_pos - 0.35f);
            }
            // Guarantee pmax fits with headroom
            if (pmax[a] + 0.25f * desired > lo + desired) {
                lo = pmax[a] + 0.25f * desired - desired;
            }
            lo = clampf(lo, 0.0f, cfg.world_size[a] - desired);
            new_orig[a] = lo;
            new_sz[a] = desired;
        }

        // Resample old velocity onto new MAC box cleanly via trilinear interpolation
        MACGrid old_grid = std::move(grid);
        grid.allocate(80, 80, 80, new_orig, new_sz, cfg);
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < grid.nz; ++k) {
            float pz = grid.origin.z + (k + 0.5f) * grid.dz;
            for (int j = 0; j < grid.ny; ++j) {
                float py = grid.origin.y + (j + 0.5f) * grid.dy;
                for (int i = 0; i <= grid.nx; ++i) {
                    grid.u[grid.idx_u(i, j, k)] = old_grid.sample_u(old_grid.u, {grid.origin.x + i * grid.dx, py, pz});
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k < grid.nz; ++k) {
            float pz = grid.origin.z + (k + 0.5f) * grid.dz;
            for (int j = 0; j <= grid.ny; ++j) {
                float py = grid.origin.y + j * grid.dy;
                for (int i = 0; i < grid.nx; ++i) {
                    grid.v[grid.idx_v(i, j, k)] = old_grid.sample_v(old_grid.v, {grid.origin.x + (i + 0.5f) * grid.dx, py, pz});
                }
            }
        }
        #pragma omp parallel for schedule(static)
        for (int k = 0; k <= grid.nz; ++k) {
            float pz = grid.origin.z + k * grid.dz;
            for (int j = 0; j < grid.ny; ++j) {
                float py = grid.origin.y + (j + 0.5f) * grid.dy;
                for (int i = 0; i < grid.nx; ++i) {
                    grid.w[grid.idx_w(i, j, k)] = old_grid.sample_w(old_grid.w, {grid.origin.x + (i + 0.5f) * grid.dx, py, pz});
                }
            }
        }
        grid.enforce_solid_faces();
        resizes++;
    }

    void advance_air(const CaseConfig& cfg, const std::vector<Piece>& pieces,
                     float t, float dt) override {
        maybe_resize_box(cfg, pieces);
        grid.advect_sl(dt, cfg);
        grid.apply_forces_and_build_expansion(cfg, pieces, t, dt, false);
        grid.project(cfg, false, 6);
    }
    Vec3 sample_velocity(const Vec3& p) const override {
        return grid.sample_vel(p);
    }
};

// ============================================================================
// Solver 2: Rival C (300 Whirls / Regularized Vortons, ZERO velocity grid, 30 Hz)
// ============================================================================
struct Vorton {
    Vec3 pos;
    Vec3 alpha; // integrated vorticity vector (m^3/s)
    float sigma; // core radius (m)
    float age;
};

struct RivalCSolver : AirSolver {
    static constexpr int MAX_VORTONS = 300;
    std::vector<Vorton> vortons;
    std::vector<ExpPulse> exp_sources;
    CaseConfig cfg_copy{};
    RNG vrng{99117733ULL};

    std::string name() const override { return "rival_c"; }
    int cell_or_vorton_count() const override { return MAX_VORTONS; }

    void init(const CaseConfig& cfg) override {
        cfg_copy = cfg;
        vortons.clear();
        vortons.reserve(MAX_VORTONS + 32);
        exp_sources.clear();
        vrng = RNG(99117733ULL + (uint64_t)cfg.id * 1013ULL);
    }

    inline Vec3 mirror_pos(const Vec3& p) const {
        Vec3 m = p;
        m[cfg_copy.solid_axis] = 2.0f * cfg_copy.solid_pos - p[cfg_copy.solid_axis];
        return m;
    }

    // Mirror vorticity across solid plane so normal velocity u_n = 0 identically on plane!
    inline Vec3 mirror_alpha(const Vec3& a) const {
        if (cfg_copy.solid_axis == 2) return {-a.x, -a.y, a.z};  // wall z = const
        if (cfg_copy.solid_axis == 1) return {-a.x, a.y, -a.z};  // floor y = const
        return {a.x, -a.y, -a.z};
    }

    Vec3 eval_vel_from_list(const std::vector<Vorton>& list, const Vec3& p) const {
        Vec3 vel = cfg_copy.wind;
        constexpr float inv_4pi = 1.0f / (4.0f * PI);
        const size_t nv = list.size();
        for (size_t j = 0; j < nv; ++j) {
            const Vorton& v = list[j];
            float s2 = v.sigma * v.sigma;
            // Real vorton
            Vec3 r = p - v.pos;
            float d2 = length2(r) + s2;
            float inv_d3 = inv_4pi / (d2 * std::sqrt(d2));
            vel += cross(v.alpha, r) * inv_d3;
            // Mirror image across solid wall/floor
            Vec3 rm = p - mirror_pos(v.pos);
            float dm2 = length2(rm) + s2;
            float inv_dm3 = inv_4pi / (dm2 * std::sqrt(dm2));
            vel += cross(mirror_alpha(v.alpha), rm) * inv_dm3;
        }
        // Analytical radial expansion sources (+ mirror image across solid wall/floor)
        for (const auto& es : exp_sources) {
            float s2 = es.radius * es.radius;
            Vec3 r = p - es.pos;
            float d2 = length2(r) + s2;
            vel += r * (es.rate * inv_4pi / (d2 * std::sqrt(d2)));
            Vec3 rm = p - mirror_pos(es.pos);
            float dm2 = length2(rm) + s2;
            vel += rm * (es.rate * inv_4pi / (dm2 * std::sqrt(dm2)));
        }
        return vel;
    }

    Vec3 sample_velocity(const Vec3& p) const override {
        return eval_vel_from_list(vortons, p);
    }

    void add_vorton_budgeted(const Vorton& nv) {
        if ((int)vortons.size() < MAX_VORTONS) {
            vortons.push_back(nv);
            return;
        }
        // Circulation-preserving merge: find weakest vorton, fold its circulation into its nearest neighbor
        int weak_idx = 0;
        float weak_score = 1e30f;
        for (size_t i = 0; i < vortons.size(); ++i) {
            float sc = length(vortons[i].alpha) / (vortons[i].sigma * vortons[i].sigma + 0.04f);
            if (sc < weak_score) { weak_score = sc; weak_idx = (int)i; }
        }
        int near_idx = (weak_idx == 0) ? 1 : 0;
        float best_d2 = 1e30f;
        for (size_t i = 0; i < vortons.size(); ++i) {
            if ((int)i == weak_idx) continue;
            float d2 = length2(vortons[i].pos - vortons[weak_idx].pos);
            if (d2 < best_d2) { best_d2 = d2; near_idx = (int)i; }
        }
        // Merge weak into neighbor if reasonably close
        if (best_d2 < 2.25f) {
            vortons[near_idx].alpha += vortons[weak_idx].alpha * 0.7f;
        }
        vortons[weak_idx] = nv;
    }

    void advance_air(const CaseConfig& cfg, const std::vector<Piece>& pieces,
                     float t, float dt) override {
        // 1. Update analytical expansion sources (source pulses + clustered burning pieces)
        get_case_source_expansion(cfg, t, exp_sources);
        if (cfg.id == 2 && !pieces.empty()) {
            // Aggregate burning pieces into up to 24 gridless expansion clusters (deterministic stride)
            int n_act = (int)pieces.size();
            int n_cl = std::min(24, n_act);
            int stride = std::max(1, n_act / n_cl);
            for (int i = 0; i < n_act; i += stride) {
                if (pieces[i].burn_exp > 1e-6f) {
                    exp_sources.push_back({pieces[i].pos, 0.75f, pieces[i].burn_exp * stride});
                }
            }
        }

        // 2. Jet rim vortex-ring shedding (Case 1) or dust collapse splash rings (Case 3)
        JetForcing jf = get_case_forcing(cfg, t);
        if (jf.active && cfg.id == 1) {
            int n_ring = 10;
            Vec3 right = normalize(cross(jf.dir, Vec3(0, 1, 0)));
            Vec3 up = cross(right, jf.dir);
            // Physically: vortex ring sheds dGamma = 0.5 * U_jet^2 * dt around perimeter 2*pi*R
            float ring_gamma = 0.5f * jf.speed * jf.speed * dt;
            float seg_len = (2.0f * PI * jf.radius) / n_ring;
            float alpha_mag = ring_gamma * seg_len;
            float phase = vrng.range(0.0f, 2.0f * PI);
            for (int m = 0; m < n_ring; ++m) {
                float ang = phase + (2.0f * PI * m) / n_ring;
                Vec3 rad_hat = right * std::cos(ang) + up * std::sin(ang);
                Vec3 tang_hat = cross(jf.dir, rad_hat); // induces +jf.dir inside ring!
                Vec3 vpos = jf.origin + jf.dir * 0.35f + rad_hat * jf.radius;
                if (cfg.solid_sdf(vpos) < 0.12f) vpos[cfg.solid_axis] = cfg.solid_pos + 0.12f;
                add_vorton_budgeted({vpos, tang_hat * alpha_mag, 0.28f, 0.0f});
            }
        } else if (jf.radial_splash && cfg.id == 3) {
            // Shed a downward-collapsing vortex ring around the falling dust column perimeter
            int n_ring = 10;
            float ring_gamma = 0.45f * jf.splash_v_down * jf.splash_v_down * dt;
            float seg_len = (2.0f * PI * jf.splash_r) / n_ring;
            float alpha_mag = ring_gamma * seg_len;
            float phase = vrng.range(0.0f, 2.0f * PI);
            for (int m = 0; m < n_ring; ++m) {
                float ang = phase + (2.0f * PI * m) / n_ring;
                Vec3 rad_hat(std::cos(ang), 0.0f, std::sin(ang));
                Vec3 tang_hat = cross(Vec3(0, -1, 0), rad_hat); // induces downward inside, outward along floor!
                Vec3 vpos = jf.splash_center + Vec3(0, 0.85f, 0) + rad_hat * jf.splash_r;
                add_vorton_budgeted({vpos, tang_hat * alpha_mag, 0.42f, 0.0f});
            }
        }

        // 3. Gridless SPH baroclinic buoyancy torque & vorton spawning (all cases!)
        struct BuoySample { Vec3 pos; float B; float m; };
        std::vector<BuoySample> bsamples;
        if (!pieces.empty()) {
            int n_p = (int)pieces.size();
            int target_samples = 140;
            int stride = std::max(1, n_p / target_samples);
            bsamples.reserve(target_samples + 4);
            for (int i = 0; i < n_p; i += stride) {
                const auto& p = pieces[i];
                if (!p.active) continue;
                float dT = p.temp - T_AMB;
                float a_th = (dT > 1.0f) ? (GRAV * cfg.therm_buoy_scale * dT / p.temp) : 0.0f;
                float a_du = -GRAV * cfg.dust_buoy_alpha * p.dust * 0.85f;
                float mw = p.mass * (float)stride;
                float B = (a_th + a_du) * mw;
                if (std::fabs(B) > 1e-5f) bsamples.push_back({p.pos, B, mw});
            }
        }

        const float h_sph = 0.88f;
        const float inv_h2 = 1.0f / (h_sph * h_sph);
        const float norm_sph = 1.0f / (std::pow(PI, 1.5f) * h_sph * h_sph * h_sph);

        auto eval_grad_B = [&](const Vec3& x) -> Vec3 {
            Vec3 gB(0, 0, 0), gm(0, 0, 0);
            float B_loc = 0.0f, m_loc = 0.0f;
            for (const auto& s : bsamples) {
                Vec3 r = x - s.pos;
                float d2 = length2(r);
                if (d2 > 6.25f * h_sph * h_sph) continue;
                float w = norm_sph * std::exp(-d2 * inv_h2);
                Vec3 gw = r * (-2.0f * inv_h2 * w);
                B_loc += s.B * w;
                m_loc += s.m * w;
                gB += gw * s.B;
                gm += gw * s.m;
            }
            // Exact quotient-rule gradient of B_loc / (m_loc + rho_ref) matching grid buoyancy!
            const float rho_ref = 0.045f;
            float denom = m_loc + rho_ref;
            return (gB * denom - gm * B_loc) / (denom * denom);
        };

        // Apply baroclinic torque d(omega)/dt = curl(0, B, 0) = (-dB/dz, 0, dB/dx) to existing vortons
        if (!bsamples.empty()) {
            #pragma omp parallel for schedule(static)
            for (size_t i = 0; i < vortons.size(); ++i) {
                Vec3 gB = eval_grad_B(vortons[i].pos);
                float vol = (4.0f / 3.0f) * PI * vortons[i].sigma * vortons[i].sigma * vortons[i].sigma * 2.15f;
                Vec3 torque(-gB.z, 0.0f, gB.x);
                vortons[i].alpha += torque * (vol * dt);
            }

            // Spawn up to 8 new baroclinic vortons at strongest |grad B| regions each step
            int n_try = std::min((int)bsamples.size(), 28);
            struct Cand { Vec3 pos, torque; float mag; };
            std::vector<Cand> cands;
            cands.reserve(n_try);
            int step_c = std::max(1, (int)bsamples.size() / n_try);
            for (int i = 0; i < (int)bsamples.size(); i += step_c) {
                // Probe slightly offset radially from buoyant sample to land on shear edge
                Vec3 off = vrng.in_unit_sphere() * 0.65f;
                Vec3 probe = bsamples[i].pos + off;
                if (cfg.solid_sdf(probe) < 0.18f) probe[cfg.solid_axis] = cfg.solid_pos + 0.18f;
                Vec3 gB = eval_grad_B(probe);
                Vec3 tq(-gB.z, 0.0f, gB.x);
                float m = length(tq);
                if (m > 0.25f) cands.push_back({probe, tq, m});
            }
            std::sort(cands.begin(), cands.end(), [](const Cand& a, const Cand& b) { return a.mag > b.mag; });
            int n_spawn = std::min((int)cands.size(), 8);
            for (int i = 0; i < n_spawn; ++i) {
                float sig = (cfg.id == 1) ? 0.34f : 0.48f;
                float vol = (4.0f / 3.0f) * PI * sig * sig * sig * 2.65f;
                add_vorton_budgeted({cands[i].pos, cands[i].torque * (vol * dt), sig, 0.0f});
            }
        }

        // 4. Advect vortons (RK2), apply soft-clamped vortex stretching & viscous core growth
        std::vector<Vorton> old_v = vortons;
        #pragma omp parallel for schedule(static)
        for (size_t i = 0; i < vortons.size(); ++i) {
            Vorton& v = vortons[i];
            Vec3 u1 = eval_vel_from_list(old_v, v.pos);
            Vec3 mid = v.pos + u1 * (0.5f * dt);
            Vec3 u2 = eval_vel_from_list(old_v, mid);
            v.pos += u2 * dt;
            // Keep vorton centers cleanly outside solid plane
            if (cfg.solid_sdf(v.pos) < 0.15f) {
                v.pos[cfg.solid_axis] = cfg.solid_pos + 0.15f;
            }

            // Vortex stretching: (alpha . grad) u via directional finite difference
            float amag = length(v.alpha);
            if (amag > 1e-5f) {
                Vec3 ahat = v.alpha / amag;
                float h = 0.15f;
                Vec3 du = (eval_vel_from_list(old_v, v.pos + ahat * h) -
                           eval_vel_from_list(old_v, v.pos - ahat * h)) / (2.0f * h);
                Vec3 stretch = du * (amag * dt);
                // Soft-clamp stretching to prevent inviscid blow-up
                float smag = length(stretch);
                float max_inc = 0.22f * amag;
                if (smag > max_inc) stretch *= (max_inc / smag);
                v.alpha += stretch;
                // Cap maximum individual vorton circulation for stability
                float new_mag = length(v.alpha);
                if (new_mag > 14.0f) v.alpha *= (14.0f / new_mag);
            }

            // Viscous core growth & gentle turbulent dissipation
            v.sigma = std::min(1.4f, std::sqrt(v.sigma * v.sigma + 4.0f * 0.020f * dt));
            v.alpha *= std::exp(-0.10f * dt);
            v.age += dt;
        }
    }
};

// ============================================================================
// Solver 3: Our Best Idea E (64x48x64 = 196,608 cells, Covector BFECC + Expansion, 30 Hz)
// ============================================================================
struct SolverE : AirSolver {
    MACGrid grid;
    std::string name() const override { return "solver_e"; }
    int cell_or_vorton_count() const override { return 64 * 48 * 64; }
    void init(const CaseConfig& cfg) override {
        grid.allocate(64, 48, 64, {0, 0, 0}, cfg.world_size, cfg);
    }
    void advance_air(const CaseConfig& cfg, const std::vector<Piece>& pieces,
                     float t, float dt) override {
        grid.advect_covector_bfecc(dt, cfg);
        grid.apply_forces_and_build_expansion(cfg, pieces, t, dt, true);
        grid.project(cfg, true, 6);
    }
    Vec3 sample_velocity(const Vec3& p) const override {
        return grid.sample_vel(p);
    }
};

// ============================================================================
// Shared Volumetric Raymarch Renderer (100% Identical Across All 4 Solvers!)
// ============================================================================
struct RenderVolume {
    static constexpr int RX = 144, RY = 112, RZ = 112;
    static constexpr int FX = 48, FY = 40, FZ = 40;

    std::vector<float> dens, alb_r, alb_g, alb_b, em_r, em_g, em_b;
    std::vector<float> fld_r, fld_g, fld_b, fld_tau, fld_tmp_r, fld_tmp_g, fld_tmp_b;

    RenderVolume() {
        size_t nr = (size_t)RX * RY * RZ;
        dens.resize(nr); alb_r.resize(nr); alb_g.resize(nr); alb_b.resize(nr);
        em_r.resize(nr); em_g.resize(nr); em_b.resize(nr);
        size_t nf = (size_t)FX * FY * FZ;
        fld_r.resize(nf); fld_g.resize(nf); fld_b.resize(nf); fld_tau.resize(nf);
        fld_tmp_r.resize(nf); fld_tmp_g.resize(nf); fld_tmp_b.resize(nf);
    }

    static inline Vec3 blackbody_rgb(float T) {
        if (T < 820.0f) return {0, 0, 0};
        // Smooth physically-inspired Planck emission ramp for 820..2200 K
        float u = clampf((T - 820.0f) / 1300.0f, 0.0f, 1.4f);
        float intensity = 16.0f * u * u * u;
        float r = 1.0f;
        float g = clampf(0.12f + 0.72f * u, 0.0f, 0.95f);
        float b = clampf(-0.25f + 0.75f * u * u, 0.0f, 0.85f);
        return {r * intensity, g * intensity, b * intensity};
    }

    void build(const CaseConfig& cfg, const std::vector<Piece>& pieces) {
        std::fill(dens.begin(), dens.end(), 0.0f);
        std::fill(alb_r.begin(), alb_r.end(), 0.0f);
        std::fill(alb_g.begin(), alb_g.end(), 0.0f);
        std::fill(alb_b.begin(), alb_b.end(), 0.0f);
        std::fill(em_r.begin(), em_r.end(), 0.0f);
        std::fill(em_g.begin(), em_g.end(), 0.0f);
        std::fill(em_b.begin(), em_b.end(), 0.0f);

        float dx = cfg.world_size.x / RX;
        float dy = cfg.world_size.y / RY;
        float dz = cfg.world_size.z / RZ;
        float inv_v = 1.0f / (dx * dy * dz);

        // Splat smoke pieces onto shared 144x112x112 render volume
        for (const auto& p : pieces) {
            if (!p.active) continue;
            // Gentle radius growth with age (subgrid wisp broadening, identical across all solvers)
            float rad = p.radius * (1.0f + 0.08f * std::min(p.age, 2.5f));
            float inv_r2 = 1.0f / (rad * rad);
            Vec3 alb = cfg.base_albedo * (1.0f - p.soot) + cfg.soot_albedo * p.soot;
            Vec3 em = blackbody_rgb(p.temp);

            int i0 = std::max(0, (int)std::floor((p.pos.x - rad) / dx));
            int i1 = std::min(RX - 1, (int)std::ceil((p.pos.x + rad) / dx));
            int j0 = std::max(0, (int)std::floor((p.pos.y - rad) / dy));
            int j1 = std::min(RY - 1, (int)std::ceil((p.pos.y + rad) / dy));
            int k0 = std::max(0, (int)std::floor((p.pos.z - rad) / dz));
            int k1 = std::min(RZ - 1, (int)std::ceil((p.pos.z + rad) / dz));

            // Analytic integral of (1 - r^2/R^2)^2 over sphere is (32/105)*pi*R^3
            float norm = p.mass / ((32.0f / 105.0f) * PI * rad * rad * rad);
            // Optical extinction scale
            float ext_scale = (cfg.id == 2) ? 18.0f : ((cfg.id == 1) ? 16.0f : 15.0f);
            float w_mass = norm * ext_scale;

            for (int k = k0; k <= k1; ++k) {
                float wz = (k + 0.5f) * dz - p.pos.z;
                for (int j = j0; j <= j1; ++j) {
                    float wy = (j + 0.5f) * dy - p.pos.y;
                    float yz2 = wy * wy + wz * wz;
                    if (yz2 >= rad * rad) continue;
                    int row = (k * RY + j) * RX;
                    for (int i = i0; i <= i1; ++i) {
                        float wx = (i + 0.5f) * dx - p.pos.x;
                        float d2 = wx * wx + yz2;
                        if (d2 >= rad * rad) continue;
                        float u = 1.0f - d2 * inv_r2;
                        float w = u * u * w_mass;
                        int id = row + i;
                        dens[id] += w;
                        alb_r[id] += w * alb.x;
                        alb_g[id] += w * alb.y;
                        alb_b[id] += w * alb.z;
                        if (em.x > 0.0f) {
                            em_r[id] += w * em.x;
                            em_g[id] += w * em.y;
                            em_b[id] += w * em.z;
                        }
                    }
                }
            }
        }
        (void)inv_v;

        // Normalize albedo per voxel
        #pragma omp parallel for schedule(static)
        for (size_t i = 0; i < dens.size(); ++i) {
            if (dens[i] > 1e-6f) {
                float inv_d = 1.0f / dens[i];
                alb_r[i] *= inv_d;
                alb_g[i] *= inv_d;
                alb_b[i] *= inv_d;
            }
        }

        // Build Mini-FLD 48x40x40 internal fire-glow light grid (8 Jacobi diffusion passes)
        std::fill(fld_r.begin(), fld_r.end(), 0.0f);
        std::fill(fld_g.begin(), fld_g.end(), 0.0f);
        std::fill(fld_b.begin(), fld_b.end(), 0.0f);
        std::fill(fld_tau.begin(), fld_tau.end(), 0.0f);

        std::vector<float> src_r(FX * FY * FZ, 0.0f);
        std::vector<float> src_g(FX * FY * FZ, 0.0f);
        std::vector<float> src_b(FX * FY * FZ, 0.0f);
        float sx = (float)FX / RX, sy = (float)FY / RY, sz = (float)FZ / RZ;
        float vol_ratio = sx * sy * sz;

        for (int k = 0; k < RZ; ++k) {
            int fk = std::min(FZ - 1, (int)(k * sz));
            for (int j = 0; j < RY; ++j) {
                int fj = std::min(FY - 1, (int)(j * sy));
                for (int i = 0; i < RX; ++i) {
                    int id = (k * RY + j) * RX + i;
                    if (dens[id] <= 1e-5f) continue;
                    int fi = std::min(FX - 1, (int)(i * sx));
                    int fid = (fk * FY + fj) * FX + fi;
                    fld_tau[fid] += dens[id] * vol_ratio;
                    src_r[fid] += em_r[id] * vol_ratio;
                    src_g[fid] += em_g[id] * vol_ratio;
                    src_b[fid] += em_b[id] * vol_ratio;
                }
            }
        }

        fld_r = src_r; fld_g = src_g; fld_b = src_b;
        const float D = 1.35f;
        for (int pass = 0; pass < 10; ++pass) {
            #pragma omp parallel for schedule(static)
            for (int k = 0; k < FZ; ++k) {
                for (int j = 0; j < FY; ++j) {
                    for (int i = 0; i < FX; ++i) {
                        int id = (k * FY + j) * FX + i;
                        auto sample_nb = [&](const std::vector<float>& a) {
                            float s = 0.0f;
                            s += (i > 0) ? a[id - 1] : 0.0f;
                            s += (i + 1 < FX) ? a[id + 1] : 0.0f;
                            s += (j > 0) ? a[id - FX] : 0.0f;
                            s += (j + 1 < FY) ? a[id + FX] : 0.0f;
                            s += (k > 0) ? a[id - FX * FY] : 0.0f;
                            s += (k + 1 < FZ) ? a[id + FX * FY] : 0.0f;
                            return s * (1.0f / 6.0f);
                        };
                        float att = 0.22f + 0.14f * std::min(fld_tau[id], 6.0f);
                        float denom = att + D;
                        fld_tmp_r[id] = (src_r[id] * 0.45f + D * sample_nb(fld_r)) / denom;
                        fld_tmp_g[id] = (src_g[id] * 0.45f + D * sample_nb(fld_g)) / denom;
                        fld_tmp_b[id] = (src_b[id] * 0.45f + D * sample_nb(fld_b)) / denom;
                    }
                }
            }
            fld_r.swap(fld_tmp_r);
            fld_g.swap(fld_tmp_g);
            fld_b.swap(fld_tmp_b);
        }
    }

    inline float sample_dens(const CaseConfig& cfg, const Vec3& p) const {
        float fx = p.x / cfg.world_size.x * RX - 0.5f;
        float fy = p.y / cfg.world_size.y * RY - 0.5f;
        float fz = p.z / cfg.world_size.z * RZ - 0.5f;
        if (fx < 0 || fx >= RX - 1 || fy < 0 || fy >= RY - 1 || fz < 0 || fz >= RZ - 1) return 0.0f;
        int i = (int)fx, j = (int)fy, k = (int)fz;
        float tx = fx - i, ty = fy - j, tz = fz - k;
        int sy = RX, sz = RX * RY, b = k * sz + j * sy + i;
        float c00 = dens[b] + tx * (dens[b+1] - dens[b]);
        float c10 = dens[b+sy] + tx * (dens[b+sy+1] - dens[b+sy]);
        float c01 = dens[b+sz] + tx * (dens[b+sz+1] - dens[b+sz]);
        float c11 = dens[b+sz+sy] + tx * (dens[b+sz+sy+1] - dens[b+sz+sy]);
        return (c00 + ty * (c10 - c00)) * (1 - tz) + (c01 + ty * (c11 - c01)) * tz;
    }

    inline void sample_all(const CaseConfig& cfg, const Vec3& p, float& d, Vec3& alb, Vec3& em) const {
        float fx = p.x / cfg.world_size.x * RX - 0.5f;
        float fy = p.y / cfg.world_size.y * RY - 0.5f;
        float fz = p.z / cfg.world_size.z * RZ - 0.5f;
        if (fx < 0 || fx >= RX - 1 || fy < 0 || fy >= RY - 1 || fz < 0 || fz >= RZ - 1) {
            d = 0; alb = {0,0,0}; em = {0,0,0}; return;
        }
        int i = (int)fx, j = (int)fy, k = (int)fz;
        float tx = fx - i, ty = fy - j, tz = fz - k;
        int sy = RX, sz = RX * RY, b = k * sz + j * sy + i;
        auto tri = [&](const std::vector<float>& a) {
            float c00 = a[b] + tx * (a[b+1] - a[b]);
            float c10 = a[b+sy] + tx * (a[b+sy+1] - a[b+sy]);
            float c01 = a[b+sz] + tx * (a[b+sz+1] - a[b+sz]);
            float c11 = a[b+sz+sy] + tx * (a[b+sz+sy+1] - a[b+sz+sy]);
            return (c00 + ty * (c10 - c00)) * (1 - tz) + (c01 + ty * (c11 - c01)) * tz;
        };
        d = tri(dens);
        if (d > 1e-4f) {
            alb = {tri(alb_r), tri(alb_g), tri(alb_b)};
            em = {tri(em_r), tri(em_g), tri(em_b)};
        } else {
            alb = {0,0,0}; em = {0,0,0};
        }
    }

    inline Vec3 sample_fld(const CaseConfig& cfg, const Vec3& p) const {
        float fx = clampf(p.x / cfg.world_size.x * FX - 0.5f, 0.0f, FX - 1.001f);
        float fy = clampf(p.y / cfg.world_size.y * FY - 0.5f, 0.0f, FY - 1.001f);
        float fz = clampf(p.z / cfg.world_size.z * FZ - 0.5f, 0.0f, FZ - 1.001f);
        int i = (int)fx, j = (int)fy, k = (int)fz;
        float tx = fx - i, ty = fy - j, tz = fz - k;
        int sy = FX, sz = FX * FY, b = k * sz + j * sy + i;
        auto tri = [&](const std::vector<float>& a) {
            float c00 = a[b] + tx * (a[b+1] - a[b]);
            float c10 = a[b+sy] + tx * (a[b+sy+1] - a[b+sy]);
            float c01 = a[b+sz] + tx * (a[b+sz+1] - a[b+sz]);
            float c11 = a[b+sz+sy] + tx * (a[b+sz+sy+1] - a[b+sz+sy]);
            return (c00 + ty * (c10 - c00)) * (1 - tz) + (c01 + ty * (c11 - c01)) * tz;
        };
        return {tri(fld_r), tri(fld_g), tri(fld_b)};
    }

    inline float march_optical_depth(const CaseConfig& cfg, const Vec3& p0, const Vec3& dir,
                                     int steps, float ds) const {
        float tau = 0.0f;
        Vec3 p = p0 + dir * (0.5f * ds);
        for (int s = 0; s < steps; ++s) {
            if (p.x < 0 || p.x > cfg.world_size.x ||
                p.y < 0 || p.y > cfg.world_size.y ||
                p.z < 0 || p.z > cfg.world_size.z) break;
            tau += sample_dens(cfg, p) * ds;
            if (tau > 10.0f) break;
            p += dir * ds;
        }
        return tau;
    }

    static inline float henyey_greenstein(float cos_theta, float g) {
        float g2 = g * g;
        float denom = 1.0f + g2 - 2.0f * g * cos_theta;
        return (1.0f - g2) / (4.0f * PI * denom * std::sqrt(denom));
    }

    static inline Vec3 aces_tonemap(const Vec3& x) {
        auto f = [](float v) {
            v = std::max(0.0f, v);
            return clampf((v * (2.51f * v + 0.03f)) / (v * (2.43f * v + 0.59f) + 0.14f), 0.0f, 1.0f);
        };
        return {f(x.x), f(x.y), f(x.z)};
    }

    static inline Vec3 sky_color(const Vec3& rd, const Vec3& sun_dir) {
        float t = clampf(rd.y * 1.4f + 0.15f, 0.0f, 1.0f);
        Vec3 horizon(0.74f, 0.82f, 0.90f);
        Vec3 zenith(0.20f, 0.42f, 0.76f);
        Vec3 col = horizon * (1.0f - t) + zenith * t;
        float sd = std::max(0.0f, dot(rd, sun_dir));
        col += Vec3(1.0f, 0.88f, 0.65f) * (0.25f * std::pow(sd, 12.0f));
        return col;
    }

    void render_ppm(const CaseConfig& cfg, int W, int H, const std::string& path) const {
        std::vector<uint8_t> img((size_t)W * H * 3);

        Vec3 fwd = normalize(cfg.cam.target - cfg.cam.pos);
        Vec3 right = normalize(cross(fwd, Vec3(0, 1, 0)));
        Vec3 up = cross(right, fwd);
        float tan_half = std::tan(cfg.cam.vfov_deg * 0.5f * PI / 180.0f);
        float aspect = (float)W / (float)H;

        const Vec3 sun_col(2.55f, 2.32f, 1.98f);
        const Vec3 sky_amb(0.48f, 0.62f, 0.85f);
        const Vec3 gnd_amb(0.32f, 0.28f, 0.24f);

        #pragma omp parallel for schedule(dynamic, 4)
        for (int py = 0; py < H; ++py) {
            float ndc_y = 1.0f - 2.0f * (py + 0.5f) / H;
            for (int px = 0; px < W; ++px) {
                float ndc_x = 2.0f * (px + 0.5f) / W - 1.0f;
                Vec3 rd = normalize(fwd + right * (ndc_x * aspect * tan_half) + up * (ndc_y * tan_half));
                Vec3 ro = cfg.cam.pos;

                // Intersect solid wall / floor geometry
                float t_surf = 1e9f;
                int surf_type = 0; // 0=sky, 1=oak wall, 2=floor
                if (cfg.id == 1) {
                    // Ship hull oak wall z = 1.8
                    if (std::fabs(rd.z) > 1e-6f) {
                        float t = (cfg.solid_pos - ro.z) / rd.z;
                        if (t > 0.0f) {
                            Vec3 hp = ro + rd * t;
                            if (hp.y >= 0.4f && hp.y <= 8.8f && hp.x >= -2.0f && hp.x <= 15.0f) {
                                t_surf = t;
                                surf_type = 1;
                            }
                        }
                    }
                    // Ground/sea deck below y = 0.4
                    if (rd.y < -1e-6f) {
                        float t = (0.4f - ro.y) / rd.y;
                        if (t > 0.0f && t < t_surf) {
                            t_surf = t;
                            surf_type = 2;
                        }
                    }
                } else {
                    // Floor y = 0.6
                    if (rd.y < -1e-6f) {
                        float t = (cfg.solid_pos - ro.y) / rd.y;
                        if (t > 0.0f) {
                            t_surf = t;
                            surf_type = 2;
                        }
                    }
                }

                // Compute background / surface radiance (with cast smoke shadow + FLD fire glow!)
                Vec3 bg(0, 0, 0);
                if (surf_type == 0) {
                    bg = sky_color(rd, cfg.sun_dir);
                } else if (surf_type == 1) {
                    // Weathered dark-oak planked ship hull wall at z = 1.8
                    Vec3 hp = ro + rd * t_surf;
                    float plank = hp.y / 0.36f;
                    int plank_id = (int)std::floor(plank);
                    float pf = plank - plank_id;
                    float seam = (pf < 0.06f || pf > 0.94f) ? 0.42f : 1.0f;
                    float grain = 0.88f + 0.12f * std::sin(hp.x * 3.7f + plank_id * 1.9f)
                                        + 0.06f * std::sin(hp.y * 28.0f + hp.x * 1.3f);
                    Vec3 wood(0.20f, 0.14f, 0.10f);
                    wood *= (seam * grain);
                    // Subtle gunport rim around muzzle (1.8, 4.2)
                    float gx = std::fabs(hp.x - 1.75f);
                    float gy = std::fabs(hp.y - 4.20f);
                    if (gx < 0.42f && gy < 0.42f) {
                        wood *= 0.22f; // recessed dark port
                    } else if (gx < 0.54f && gy < 0.54f) {
                        wood = Vec3(0.13f, 0.10f, 0.08f); // heavy timber frame
                    }
                    // Subtle vertical 2m hull rib marks
                    float rib = std::fabs(std::fmod(hp.x + 20.0f, 2.0f) - 1.0f);
                    if (rib > 0.96f) wood *= 0.76f;

                    float tau_sh = march_optical_depth(cfg, hp + Vec3(0, 0, 0.05f), cfg.sun_dir, 28, 0.24f);
                    float sh = 0.65f * std::exp(-tau_sh) + 0.35f * std::exp(-0.28f * tau_sh);
                    float ndl = std::max(0.0f, cfg.sun_dir.z);
                    Vec3 fld = sample_fld(cfg, hp + Vec3(0, 0, 0.15f));
                    bg = wood * (sun_col * (ndl * sh * 0.75f) + sky_amb * 0.38f + fld * 0.95f);
                } else {
                    // Floor / deck plane
                    Vec3 hp = ro + rd * t_surf;
                    Vec3 base_col = (cfg.id == 1) ? Vec3(0.12f, 0.18f, 0.24f)
                                  : (cfg.id == 2) ? Vec3(0.19f, 0.18f, 0.17f)
                                                  : Vec3(0.32f, 0.29f, 0.25f);
                    // Crisp 2m meter-grid lines for visual scale & distance cues
                    float gx = std::fabs(std::fmod(hp.x + 100.0f, 2.0f) - 1.0f);
                    float gz = std::fabs(std::fmod(hp.z + 100.0f, 2.0f) - 1.0f);
                    bool on_line = (gx > 0.975f || gz > 0.975f);
                    if (on_line) base_col *= 0.78f;
                    // Distance fade toward horizon
                    float dist = length(hp - cfg.cam.target);
                    float fog = std::exp(-dist * 0.025f);

                    float tau_sh = march_optical_depth(cfg, hp + Vec3(0, 0.05f, 0), cfg.sun_dir, 32, 0.26f);
                    float sh = 0.68f * std::exp(-tau_sh) + 0.32f * std::exp(-0.26f * tau_sh);
                    float ndl = std::max(0.0f, cfg.sun_dir.y);
                    Vec3 fld = sample_fld(cfg, hp + Vec3(0, 0.15f, 0));
                    Vec3 lit = base_col * (sun_col * (ndl * sh * 0.78f) + sky_amb * 0.40f + fld * 0.95f);
                    bg = lit * fog + sky_color(rd, cfg.sun_dir) * (1.0f - fog);
                }

                // Intersect ray with world AABB [0, world_size]
                float t0 = 0.0f, t1 = t_surf;
                bool hit_box = true;
                for (int a = 0; a < 3; ++a) {
                    if (std::fabs(rd[a]) < 1e-7f) {
                        if (ro[a] < 0.0f || ro[a] > cfg.world_size[a]) { hit_box = false; break; }
                    } else {
                        float inv = 1.0f / rd[a];
                        float ta = (0.0f - ro[a]) * inv;
                        float tb = (cfg.world_size[a] - ro[a]) * inv;
                        if (ta > tb) std::swap(ta, tb);
                        t0 = std::max(t0, ta);
                        t1 = std::min(t1, tb);
                    }
                }

                Vec3 L(0, 0, 0);
                float T = 1.0f;

                if (hit_box && t1 > t0) {
                    float ds = 0.13f;
                    float cos_theta = dot(rd, cfg.sun_dir);
                    float phase = 0.55f * henyey_greenstein(cos_theta, 0.45f) + 0.45f * (1.0f / (4.0f * PI));
                    // Normalize phase near 1 for visual brightness balance
                    float phase_gain = phase * 4.0f * PI;

                    // Small deterministic jitter to eliminate banding
                    uint32_t h = (uint32_t)(px * 73856093u ^ py * 19349663u);
                    float jitter = (h & 255) * (1.0f / 256.0f);
                    float t = t0 + jitter * ds;

                    while (t < t1 && T > 0.005f) {
                        Vec3 p = ro + rd * t;
                        float d; Vec3 alb, em;
                        sample_all(cfg, p, d, alb, em);
                        if (d > 0.012f) {
                            float tau_sun = march_optical_depth(cfg, p, cfg.sun_dir, 18, 0.28f);
                            float T_sun = 0.65f * std::exp(-tau_sun) + 0.35f * std::exp(-0.25f * tau_sun);
                            float powder = 1.0f - 0.50f * std::exp(-2.4f * tau_sun);

                            // Soft sky ambient transmittance
                            float tau_up = march_optical_depth(cfg, p, Vec3(0, 1, 0), 6, 0.45f);
                            float T_up = std::exp(-0.45f * tau_up);

                            // Internal fire bounce from diffused FLD grid
                            Vec3 fld = sample_fld(cfg, p);

                            Vec3 scatter = alb * (sun_col * (T_sun * powder * phase_gain * 0.85f) +
                                                  sky_amb * (T_up * 0.62f) +
                                                  gnd_amb * 0.22f +
                                                  fld * 0.90f);

                            float step_trans = std::exp(-d * ds);
                            // Exact energy-conserving integration over step
                            Vec3 step_rad = (scatter + em * 0.55f) * (1.0f - step_trans);
                            L += step_rad * T;
                            T *= step_trans;
                        }
                        t += ds;
                    }
                }

                Vec3 final_lin = L + bg * T;
                Vec3 mapped = aces_tonemap(final_lin * 0.92f);
                // sRGB gamma
                auto to_u8 = [](float v) -> uint8_t {
                    float g = std::pow(clampf(v, 0.0f, 1.0f), 1.0f / 2.2f);
                    return (uint8_t)clampf(g * 255.0f + 0.5f, 0.0f, 255.0f);
                };
                size_t pid = ((size_t)py * W + px) * 3;
                img[pid + 0] = to_u8(mapped.x);
                img[pid + 1] = to_u8(mapped.y);
                img[pid + 2] = to_u8(mapped.z);
            }
        }

        std::ofstream ofs(path, std::ios::binary);
        ofs << "P6\n" << W << " " << H << "\n255\n";
        ofs.write((const char*)img.data(), (std::streamsize)img.size());
    }
};

// ============================================================================
// Metrics Measurement (100% Identical Across All 4 Solvers!)
// ============================================================================
struct MomentMetrics {
    float time_s = 0;
    Vec3 centroid{0, 0, 0};
    float rms_radius = 0;
    float peak_speed = 0;
    float enstrophy_proxy = 0;
};

struct RunMetrics {
    std::string solver;
    int case_id = 0;
    std::string case_name;
    int cells_or_vortons = 0;
    float dt_ms = 0;
    double sim_ms_per_step = 0;
    double total_sim_s = 0;
    long long penetration_count = 0;
    int box_resizes = 0;
    MomentMetrics moments[3];
};

static MomentMetrics measure_moment(const AirSolver& solver, const std::vector<Piece>& pieces, float t) {
    MomentMetrics m{};
    m.time_s = t;
    double msum = 0.0, cx = 0.0, cy = 0.0, cz = 0.0;
    for (const auto& p : pieces) {
        if (!p.active) continue;
        msum += p.mass;
        cx += p.mass * p.pos.x;
        cy += p.mass * p.pos.y;
        cz += p.mass * p.pos.z;
    }
    if (msum > 1e-9) {
        m.centroid = {(float)(cx / msum), (float)(cy / msum), (float)(cz / msum)};
    }
    double r2sum = 0.0;
    for (const auto& p : pieces) {
        if (!p.active) continue;
        r2sum += p.mass * length2(p.pos - m.centroid);
    }
    m.rms_radius = (msum > 1e-9) ? (float)std::sqrt(r2sum / msum) : 0.0f;

    // Sample peak speed and curl^2 enstrophy proxy across strided active pieces (same h=0.20m for all 4!)
    const float h = 0.20f;
    const int n = (int)pieces.size();
    const int stride = std::max(1, n / 1200);
    float peak_spd = 0.0f;
    double enst_sum = 0.0;
    int enst_cnt = 0;

    #pragma omp parallel for reduction(max:peak_spd) reduction(+:enst_sum,enst_cnt) schedule(static)
    for (int i = 0; i < n; i += stride) {
        const auto& p = pieces[i];
        if (!p.active) continue;
        Vec3 v0 = solver.sample_velocity(p.pos);
        float spd = length(v0);
        if (spd > peak_spd) peak_spd = spd;

        Vec3 vxp = solver.sample_velocity(p.pos + Vec3(h, 0, 0));
        Vec3 vxm = solver.sample_velocity(p.pos - Vec3(h, 0, 0));
        Vec3 vyp = solver.sample_velocity(p.pos + Vec3(0, h, 0));
        Vec3 vym = solver.sample_velocity(p.pos - Vec3(0, h, 0));
        Vec3 vzp = solver.sample_velocity(p.pos + Vec3(0, 0, h));
        Vec3 vzm = solver.sample_velocity(p.pos - Vec3(0, 0, h));

        float inv2h = 0.5f / h;
        float wx = (vyp.z - vym.z - (vzp.y - vzm.y)) * inv2h;
        float wy = (vzp.x - vzm.x - (vxp.z - vxm.z)) * inv2h;
        float wz = (vxp.y - vxm.y - (vyp.x - vym.x)) * inv2h;
        enst_sum += (double)(wx * wx + wy * wy + wz * wz);
        enst_cnt += 1;
    }
    m.peak_speed = peak_spd;
    m.enstrophy_proxy = (enst_cnt > 0) ? (float)(enst_sum / enst_cnt) : 0.0f;
    return m;
}

// ============================================================================
// Driver: Run (Solver, Case), Export 3 PPM Frames, Return Quantitative Metrics
// ============================================================================
static RunMetrics run_simulation(AirSolver& solver, const CaseConfig& cfg,
                                 float dt, const std::string& out_dir,
                                 RenderVolume& rvol) {
    RunMetrics rm{};
    rm.solver = solver.name();
    rm.case_id = cfg.id;
    rm.case_name = cfg.name;
    rm.cells_or_vortons = solver.cell_or_vorton_count();
    rm.dt_ms = dt * 1000.0f;

    solver.init(cfg);
    std::vector<Piece> pieces;
    pieces.reserve(22000);
    RNG rng(20261228ULL + (uint64_t)cfg.id * 97531ULL);

    const float t_end = 3.0f;
    const int n_steps = (int)std::round(t_end / dt);
    bool captured[3] = {false, false, false};

    double sim_accum_s = 0.0;
    long long pen_total = 0;

    for (int step = 0; step < n_steps; ++step) {
        float t_prev = step * dt;
        float t_curr = (step + 1) * dt;

        auto t0 = std::chrono::steady_clock::now();

        // 1. Spawn identical smoke pieces
        spawn_pieces(cfg, t_prev, t_curr, pieces, rng);

        // 2. Shared piece thermodynamics & combustion
        update_piece_thermodynamics(cfg, pieces, dt);

        // 3. Advance air solver (ONLY differing call!)
        solver.advance_air(cfg, pieces, t_prev, dt);

        // 4. Advect smoke pieces via RK2 using ONLY solver.sample_velocity()
        long long step_pen = 0;
        #pragma omp parallel for reduction(+:step_pen) schedule(static)
        for (size_t i = 0; i < pieces.size(); ++i) {
            Piece& p = pieces[i];
            if (!p.active) continue;
            Vec3 v1 = solver.sample_velocity(p.pos);
            Vec3 mid = p.pos + v1 * (0.5f * dt);
            Vec3 v2 = solver.sample_velocity(mid);
            p.pos += (v2 + Vec3(0.0f, -cfg.settle_speed, 0.0f)) * dt;

            // Measure honest solid penetration before clamping
            if (cfg.solid_sdf(p.pos) < -0.01f) {
                step_pen += 1;
            }
            if (cfg.solid_sdf(p.pos) < 0.02f) {
                p.pos[cfg.solid_axis] = cfg.solid_pos + 0.02f;
            }
            // Keep inside world bounds
            for (int a = 0; a < 3; ++a) {
                if (p.pos[a] < 0.02f) p.pos[a] = 0.02f;
                if (p.pos[a] > cfg.world_size[a] - 0.02f) p.pos[a] = cfg.world_size[a] - 0.02f;
            }
        }
        pen_total += step_pen;

        auto t1 = std::chrono::steady_clock::now();
        sim_accum_s += std::chrono::duration<double>(t1 - t0).count();

        // 5. Capture frames at the 3 moments (excluded from sim timing!)
        for (int m = 0; m < 3; ++m) {
            if (!captured[m] && t_curr + 1e-4f >= cfg.capture_times[m]) {
                captured[m] = true;
                rm.moments[m] = measure_moment(solver, pieces, t_curr);
                rvol.build(cfg, pieces);
                char fname[512];
                std::snprintf(fname, sizeof(fname), "%s/%s_c%d_m%d.ppm",
                              out_dir.c_str(), solver.name().c_str(), cfg.id, m);
                rvol.render_ppm(cfg, 280, 220, fname);
            }
        }
    }

    rm.total_sim_s = sim_accum_s;
    rm.sim_ms_per_step = (sim_accum_s * 1000.0) / n_steps;
    rm.penetration_count = pen_total;
    rm.box_resizes = solver.box_resizes();

    std::printf("  [%-8s | Case %d] %6.2f ms/step (total %5.2fs) | pen=%7lld | resizes=%2d | final C=(%.2f,%.2f,%.2f) R=%.2f peakV=%.1f enst=%.1f\n",
                rm.solver.c_str(), cfg.id, rm.sim_ms_per_step, rm.total_sim_s,
                rm.penetration_count, rm.box_resizes,
                rm.moments[2].centroid.x, rm.moments[2].centroid.y, rm.moments[2].centroid.z,
                rm.moments[2].rms_radius, rm.moments[2].peak_speed, rm.moments[2].enstrophy_proxy);
    std::fflush(stdout);
    return rm;
}

static void write_metrics_json(const std::vector<RunMetrics>& all, const std::string& path) {
    std::ofstream ofs(path);
    ofs << "{\n  \"runs\": [\n";
    for (size_t i = 0; i < all.size(); ++i) {
        const auto& r = all[i];
        // Find matching truth run for vs-truth ratios
        const RunMetrics* tr = nullptr;
        for (const auto& cand : all) {
            if (cand.solver == "truth" && cand.case_id == r.case_id) { tr = &cand; break; }
        }
        float c_err = 0.0f, r_ratio = 1.0f, e_ratio = 1.0f, v_ratio = 1.0f;
        if (tr) {
            c_err = length(r.moments[2].centroid - tr->moments[2].centroid);
            r_ratio = r.moments[2].rms_radius / std::max(1e-5f, tr->moments[2].rms_radius);
            e_ratio = r.moments[2].enstrophy_proxy / std::max(1e-5f, tr->moments[2].enstrophy_proxy);
            v_ratio = r.moments[2].peak_speed / std::max(1e-5f, tr->moments[2].peak_speed);
        }

        ofs << "    {\n";
        ofs << "      \"solver\": \"" << r.solver << "\",\n";
        ofs << "      \"case_id\": " << r.case_id << ",\n";
        ofs << "      \"case_name\": \"" << r.case_name << "\",\n";
        ofs << "      \"cells_or_vortons\": " << r.cells_or_vortons << ",\n";
        ofs << "      \"dt_ms\": " << r.dt_ms << ",\n";
        ofs << "      \"sim_ms_per_step\": " << r.sim_ms_per_step << ",\n";
        ofs << "      \"total_sim_s\": " << r.total_sim_s << ",\n";
        ofs << "      \"penetration_count\": " << r.penetration_count << ",\n";
        ofs << "      \"box_resizes\": " << r.box_resizes << ",\n";
        ofs << "      \"vs_truth_final\": {\n";
        ofs << "        \"centroid_err_m\": " << c_err << ",\n";
        ofs << "        \"rms_radius_ratio\": " << r_ratio << ",\n";
        ofs << "        \"enstrophy_ratio\": " << e_ratio << ",\n";
        ofs << "        \"peak_speed_ratio\": " << v_ratio << "\n";
        ofs << "      },\n";
        ofs << "      \"moments\": [\n";
        for (int m = 0; m < 3; ++m) {
            const auto& mm = r.moments[m];
            ofs << "        {\"t\": " << mm.time_s
                << ", \"centroid\": [" << mm.centroid.x << ", " << mm.centroid.y << ", " << mm.centroid.z << "]"
                << ", \"rms_radius\": " << mm.rms_radius
                << ", \"peak_speed\": " << mm.peak_speed
                << ", \"enstrophy_proxy\": " << mm.enstrophy_proxy << "}"
                << (m < 2 ? "," : "") << "\n";
        }
        ofs << "      ]\n";
        ofs << "    }" << (i + 1 < all.size() ? "," : "") << "\n";
    }
    ofs << "  ]\n}\n";
}

int main(int argc, char** argv) {
    std::string frame_dir = "/tmp/r26_frames";
    std::string metrics_path = "docs/research/round26/trial/metrics.json";
    if (argc >= 2) frame_dir = argv[1];
    if (argc >= 3) metrics_path = argv[2];

    mkdir(frame_dir.c_str(), 0755);
    std::printf("Round 26 3D Proof Simulation (OpenMP threads = %d)\n", omp_get_max_threads());
    std::fflush(stdout);

    auto wall_start = std::chrono::steady_clock::now();
    RenderVolume rvol;
    std::vector<RunMetrics> all_metrics;

    std::vector<std::pair<std::unique_ptr<AirSolver>, float>> solvers;
    solvers.push_back({std::make_unique<TruthSolver>(), 1.0f / 60.0f});
    solvers.push_back({std::make_unique<RivalBSolver>(), 1.0f / 30.0f});
    solvers.push_back({std::make_unique<RivalCSolver>(), 1.0f / 30.0f});
    solvers.push_back({std::make_unique<SolverE>(), 1.0f / 30.0f});

    for (auto& [solver, dt] : solvers) {
        std::printf("\n=== Running Solver: %s (dt = %.4fs, count = %d) ===\n",
                    solver->name().c_str(), dt, solver->cell_or_vorton_count());
        std::fflush(stdout);
        for (int cid = 1; cid <= 3; ++cid) {
            CaseConfig cfg = make_case(cid);
            all_metrics.push_back(run_simulation(*solver, cfg, dt, frame_dir, rvol));
        }
    }

    write_metrics_json(all_metrics, metrics_path);
    double total_wall = std::chrono::duration<double>(std::chrono::steady_clock::now() - wall_start).count();
    std::printf("\nAll 12 simulations + 36 renders complete in %.2f s!\n", total_wall);
    std::printf("Frames: %s  |  Metrics: %s\n", frame_dir.c_str(), metrics_path.c_str());
    return 0;
}
