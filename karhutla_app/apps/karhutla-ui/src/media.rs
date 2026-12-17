use dioxus::prelude::*;

// Self-hosted fonts (zero external CDN)
static FONT_BARLOW_400_EXT: Asset = asset!("/assets/fonts/barlow-400-latin-ext.woff2");
static FONT_BARLOW_400: Asset = asset!("/assets/fonts/barlow-400-latin.woff2");
static FONT_BARLOW_500_EXT: Asset = asset!("/assets/fonts/barlow-500-latin-ext.woff2");
static FONT_BARLOW_500: Asset = asset!("/assets/fonts/barlow-500-latin.woff2");
static FONT_BARLOW_600_EXT: Asset = asset!("/assets/fonts/barlow-600-latin-ext.woff2");
static FONT_BARLOW_600: Asset = asset!("/assets/fonts/barlow-600-latin.woff2");
static FONT_BARLOW_700_EXT: Asset = asset!("/assets/fonts/barlow-700-latin-ext.woff2");
static FONT_BARLOW_700: Asset = asset!("/assets/fonts/barlow-700-latin.woff2");

static FONT_CONDENSED_600_EXT: Asset = asset!("/assets/fonts/barlow-condensed-600-latin-ext.woff2");
static FONT_CONDENSED_600: Asset = asset!("/assets/fonts/barlow-condensed-600-latin.woff2");
static FONT_CONDENSED_700_EXT: Asset = asset!("/assets/fonts/barlow-condensed-700-latin-ext.woff2");
static FONT_CONDENSED_700: Asset = asset!("/assets/fonts/barlow-condensed-700-latin.woff2");

static FONT_MONO_EXT: Asset = asset!("/assets/fonts/jetbrains-mono-latin-ext.woff2");
static FONT_MONO: Asset = asset!("/assets/fonts/jetbrains-mono-latin.woff2");

static FONT_SILK_400_EXT: Asset = asset!("/assets/fonts/silkscreen-400-latin-ext.woff2");
static FONT_SILK_400: Asset = asset!("/assets/fonts/silkscreen-400-latin.woff2");
static FONT_SILK_700_EXT: Asset = asset!("/assets/fonts/silkscreen-700-latin-ext.woff2");
static FONT_SILK_700: Asset = asset!("/assets/fonts/silkscreen-700-latin.woff2");

// Verified open-licensed Karhutla & wildfire archival footage/stills
pub static MEDIA_STANDBY: Asset = asset!("/assets/media/karhutla_standby.jpg");
pub static MEDIA_NORMAL: Asset = asset!("/assets/media/karhutla_normal.jpg");
pub static MEDIA_WASPADA: Asset = asset!("/assets/media/karhutla_waspada.jpg");
pub static MEDIA_BAHAYA: Asset = asset!("/assets/media/karhutla_bahaya.jpg");
pub static MEDIA_PEAT: Asset = asset!("/assets/media/karhutla_indonesia_peat.jpg");
pub static VIDEO_FIRE: Asset = asset!("/assets/media/karhutla_fire_loop.webm");
pub static VIDEO_SMOKE: Asset = asset!("/assets/media/karhutla_smoke_loop.webm");
pub static VIDEO_NASA_SMOKE: Asset = asset!("/assets/media/karhutla_nasa_smoke.webm");
pub static VIDEO_SAT_FIRE: Asset = asset!("/assets/media/karhutla_satellite_fire.webm");
pub static AUDIO_FIRE_ROAR: Asset = asset!("/assets/media/audio_fire_roar.ogg");
pub static AUDIO_GRASS_CRACKLE: Asset = asset!("/assets/media/audio_grass_crackle.ogg");
pub static AUDIO_DARK_SCORE: Asset = asset!("/assets/media/audio_dark_score.ogg");

#[derive(Clone, Copy, PartialEq)]
pub struct DocumentaryClip {
    pub id: &'static str,
    pub code: &'static str,
    pub chapter_num: &'static str,
    pub headline: &'static str,
    pub subtitle: &'static str,
    pub location_tag: &'static str,
    pub slate_tone: &'static str,
    pub layout_kind: &'static str,
    pub poster: Asset,
    pub video: Asset,
    pub source_credit: &'static str,
}

const DOCUMENTARY_CLIPS: [DocumentaryClip; 4] = [
    DocumentaryClip {
        id: "nasa-smoke",
        code: "REEL-01 // NASA SVS",
        chapter_num: "01",
        headline: "DETEKSI DINI",
        subtitle: "Sirkulasi asap kebakaran hutan & lahan gambut menuntut deteksi awal sebelum kobaran api meluas ke kanopi.",
        location_tag: "KALIMANTAN–SUMATRA // EARLY WARNING",
        slate_tone: "idle",
        layout_kind: "framed",
        poster: MEDIA_STANDBY,
        video: VIDEO_NASA_SMOKE,
        source_credit: "NASA Scientific Visualization Studio — Wildfires 101 (Public Domain)",
    },
    DocumentaryClip {
        id: "smoke-plume",
        code: "REEL-02 // PLUME",
        chapter_num: "02",
        headline: "KABUT ASAP",
        subtitle: "Fusi sensor debu optik (Median3 + Kalman 2-state) & gas MQ-135 menangkap lonjakan partikulat PM2.5 dan CO/VOC.",
        location_tag: "CHAMBER // KALMAN + MQ-135 FUSION",
        slate_tone: "warn",
        layout_kind: "fullbleed",
        poster: MEDIA_WASPADA,
        video: VIDEO_SMOKE,
        source_credit: "Wikimedia Commons — Pika Fire Smoke Plume (CC BY 4.0)",
    },
    DocumentaryClip {
        id: "active-fire",
        code: "REEL-03 // FLAME",
        chapter_num: "03",
        headline: "API AKTIF",
        subtitle: "Saat Fusion Index melampaui FI ≥ 55 (WASPADA) dan FI ≥ 150 (BAHAYA), aktuator kipas PWM berakselerasi menahan sebaran asap.",
        location_tag: "FIELD NODE // FSM MITIGATION",
        slate_tone: "danger",
        layout_kind: "framed",
        poster: MEDIA_BAHAYA,
        video: VIDEO_FIRE,
        source_credit: "USDA Forest Service — Long Bar Wildfire Footage (Public Domain)",
    },
    DocumentaryClip {
        id: "sat-preempt",
        code: "REEL-04 // AI +60s",
        chapter_num: "04",
        headline: "PREEMPT +60s",
        subtitle: "Regresi linear tren +60 detik memicu kipas proaktif sebelum ambang BAHAYA tercapai, dilengkapi FAILSAFE 70% bila sensor putus.",
        location_tag: "NOAA CIRA // AI FORECAST & FAILSAFE",
        slate_tone: "ok",
        layout_kind: "fullbleed",
        poster: MEDIA_NORMAL,
        video: VIDEO_SAT_FIRE,
        source_credit: "NOAA/CIRA — Where There's Smoke, There's Fire (Public Domain)",
    },
];

pub fn documentary_clips() -> &'static [DocumentaryClip] {
    &DOCUMENTARY_CLIPS
}

const ARCHIVAL_STILLS: [(&str, &str, Asset, &str); 4] = [
    (
        "CH-01",
        "Kanopi Gunung Slamet",
        MEDIA_NORMAL,
        "Hutan Tropis Indonesia (CC BY-SA 4.0)",
    ),
    (
        "CH-02",
        "Hutan Terbakar & Abu",
        MEDIA_WASPADA,
        "Lahan Hutan Terbakar Indonesia (CC BY-SA 3.0)",
    ),
    (
        "CH-03",
        "Kabut Lahan Gambut",
        MEDIA_PEAT,
        "Karhutla Gambut Indonesia (CC BY-SA 4.0)",
    ),
    (
        "CH-00",
        "Operasi Water-Bombing '97",
        MEDIA_STANDBY,
        "Arsip Defense.gov Borneo 1997 (Public Domain)",
    ),
];

pub fn archival_stills() -> &'static [(&'static str, &'static str, Asset, &'static str)] {
    &ARCHIVAL_STILLS
}

#[derive(Clone, Copy, PartialEq)]
pub struct BroadcastMedia {
    pub still: Asset,
    pub video: Option<Asset>,
    pub channel: &'static str,
    pub caption: &'static str,
    pub slate_tone: &'static str,
}

pub fn media_for_state(fsm_state: &str, has_row: bool) -> BroadcastMedia {
    if !has_row {
        return BroadcastMedia {
            still: MEDIA_STANDBY,
            video: None,
            channel: "CH-00 // STANDBY",
            caption: "ARSIP BORNEO 1997 • WATER-BOMBING • MENUNGGU TELEMETRI",
            slate_tone: "idle",
        };
    }

    match fsm_state {
        "WASPADA" => BroadcastMedia {
            still: MEDIA_WASPADA,
            video: Some(VIDEO_SMOKE),
            channel: "CH-02 // HAZE-ALERT",
            caption: "HUTAN TERBAKAR & ASAP GAMBUT • DETEKSI DINI KARHUTLA",
            slate_tone: "warn",
        },
        "BAHAYA" => BroadcastMedia {
            still: MEDIA_BAHAYA,
            video: Some(VIDEO_FIRE),
            channel: "CH-03 // WILDFIRE",
            caption: "API AKTIF KANOPY HUTAN • MITIGASI KIPAS MAKSIMAL",
            slate_tone: "danger",
        },
        "FAILSAFE" => BroadcastMedia {
            still: MEDIA_PEAT,
            video: None,
            channel: "CH-99 // NO-SIGNAL",
            caption: "KABUT GAMBUT INDONESIA • SENSOR PUTUS • FAILSAFE 70%",
            slate_tone: "fault",
        },
        _ => BroadcastMedia {
            still: MEDIA_NORMAL,
            video: None,
            channel: "CH-01 // KANOP-OK",
            caption: "KANOPI HUTAN TROPIS GUNUNG SLAMET • UDARA BERSIH",
            slate_tone: "ok",
        },
    }
}

fn face_rule(family: &str, weight: &str, url_ext: Asset, url_latin: Asset) -> String {
    format!(
        r#"@font-face {{
  font-family: "{family}";
  font-style: normal;
  font-weight: {weight};
  font-display: swap;
  src: url("{url_ext}") format("woff2");
  unicode-range: U+0100-02BA, U+02BD-02C5, U+02C7-02CC, U+02CE-02D7, U+02DD-02FF, U+0304, U+0308, U+0329, U+1D00-1DBF, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C4, U+2113, U+2C60-2C7F, U+A720-A7FF;
}}
@font-face {{
  font-family: "{family}";
  font-style: normal;
  font-weight: {weight};
  font-display: swap;
  src: url("{url_latin}") format("woff2");
  unicode-range: U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329, U+2000-206F, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD;
}}"#
    )
}

pub fn font_face_css() -> String {
    [
        face_rule("Barlow Condensed", "600", FONT_CONDENSED_600_EXT, FONT_CONDENSED_600),
        face_rule("Barlow Condensed", "700", FONT_CONDENSED_700_EXT, FONT_CONDENSED_700),
        face_rule("Barlow", "400", FONT_BARLOW_400_EXT, FONT_BARLOW_400),
        face_rule("Barlow", "500", FONT_BARLOW_500_EXT, FONT_BARLOW_500),
        face_rule("Barlow", "600", FONT_BARLOW_600_EXT, FONT_BARLOW_600),
        face_rule("Barlow", "700", FONT_BARLOW_700_EXT, FONT_BARLOW_700),
        face_rule("JetBrains Mono", "400 700", FONT_MONO_EXT, FONT_MONO),
        face_rule("Silkscreen", "400", FONT_SILK_400_EXT, FONT_SILK_400),
        face_rule("Silkscreen", "700", FONT_SILK_700_EXT, FONT_SILK_700),
    ]
    .join("\n")
}
