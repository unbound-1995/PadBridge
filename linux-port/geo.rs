mod geo {
    /// Trapezoidal DualShock 4 touchpad (wider at top rim, tapers gently downward).
    pub const TP_TOP_HW: f32 = 26.6;
    pub const TP_BOT_HW: f32 = 24.4;
    pub const TP_TOP_Y: f32 = -46.6;
    pub const TP_BOT_Y: f32 = -23.4;

    /// Lightbar strip across the top edge of the touchpad.
    pub const LIGHTBAR: (f32, f32, f32) = (0.0, -46.6, 21.6); // cx, y, half-width

    /// Analog sticks — bottom sits at y = 15.0, cleanly above the flat bottom edge
    /// (y = 18.2) so the controller shell never slices through the stick rings.
    pub const STICKS: [(f32, f32); 2] = [(-25.5, 1.5), (25.5, 1.5)];
    pub const STICK_R: f32 = 13.5;
    pub const STICK_CAP_R: f32 = 8.6;

    /// D-pad: four discrete PlayStation keys with flat/chamfered outer rims and
    /// pointed triangular tips facing INWARD toward the center.
    pub const DPAD_CENTER: (f32, f32) = (-50.5, -20.5);
    pub const DPAD_INNER_TIP: f32 = 2.8;
    pub const DPAD_SHOULDER: f32 = 6.2;
    pub const DPAD_OUTER: f32 = 12.2;
    pub const DPAD_HALF: f32 = 4.3;

    /// Face buttons cluster (Triangle, Square, Circle, Cross).
    pub const FACE_CENTER: (f32, f32) = (50.5, -20.5);
    pub const FACE_R: f32 = 5.4;
    pub const FACE: [(&str, f32, f32); 4] = [
        ("triangle", 0.0, -11.0),
        ("square", -11.0, 0.0),
        ("circle", 11.0, 0.0),
        ("cross", 0.0, 11.0),
    ];

    /// Share & Options vertical rounded capsules flanking the touchpad.
    pub const SHARE: (f32, f32) = (-32.4, -36.5);
    pub const OPTIONS: (f32, f32) = (32.4, -36.5);

    /// Center PlayStation / Home button (intentionally clean blank circle).
    pub const PS: (f32, f32) = (0.0, 2.5);
    pub const PS_R: f32 = 5.4;

    /// Authentic 3-row staggered DualShock 4 speaker grille (4-5-4 holes).
    pub const DOTS: [(f32, f32); 13] = [
        (-4.8, -16.6),
        (-1.6, -16.6),
        (1.6, -16.6),
        (4.8, -16.6),
        (-6.4, -14.2),
        (-3.2, -14.2),
        (0.0, -14.2),
        (3.2, -14.2),
        (6.4, -14.2),
        (-4.8, -11.8),
        (-1.6, -11.8),
        (1.6, -11.8),
        (4.8, -11.8),
    ];

    /// Contoured L1/R1 bumpers hugging the shoulder curve (right side; mirrored).
    pub const BUMPER_POLY: [(f32, f32); 7] = [
        (32.0, -48.6),
        (38.2, -53.2),
        (45.6, -54.8),
        (53.2, -53.8),
        (59.8, -49.2),
        (59.8, -44.8),
        (32.0, -44.8),
    ];
    /// Contoured L2/R2 triggers tucked behind bumpers (right side; mirrored).
    pub const TRIGGER_POLY: [(f32, f32); 7] = [
        (35.2, -52.8),
        (40.4, -58.2),
        (46.0, -59.8),
        (51.6, -58.4),
        (56.4, -53.2),
        (56.4, -49.6),
        (35.2, -49.6),
    ];
}

/// Authentic DualShock 4 (CUH-ZCT2) front-view silhouette — right half, mirrored.
/// Features a clean flat bottom chin (y = 18.2) clearing both analog stick rings.
const R: [(f32, f32); 24] = [
    (0.0, -46.8),
    (14.0, -46.8),
    (27.2, -46.6),
    (34.5, -49.2),
    (45.5, -51.6),
    (56.2, -50.2),
    (64.2, -45.2),
    (70.2, -37.2),
    (74.2, -25.2),
    (76.6, -11.2),
    (79.2, 4.0),
    (81.6, 19.5),
    (81.2, 33.8),
    (77.0, 45.2),
    (69.8, 51.6),
    (60.8, 51.2),
    (53.4, 45.4),
    (47.4, 34.8),
    (42.2, 22.4),
    (38.8, 18.4),
    (32.0, 18.2),
    (22.0, 18.2),
    (11.0, 18.2),
    (0.0, 18.2),
];
