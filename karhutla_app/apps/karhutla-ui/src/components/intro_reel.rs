use crate::components::icons::IcoFlame;
use crate::home_launcher::AppView;
use crate::media::{
    AUDIO_DARK_SCORE, AUDIO_FIRE_ROAR, AUDIO_GRASS_CRACKLE, MEDIA_BAHAYA, MEDIA_NORMAL,
    MEDIA_STANDBY, MEDIA_WASPADA, VIDEO_FIRE, VIDEO_NASA_SMOKE, VIDEO_SAT_FIRE, VIDEO_SMOKE,
};
use crate::state::AppState;
use crate::transport::sleep_ms;
use dioxus::prelude::*;

#[derive(Clone, Copy)]
struct VideoSourceMeta {
    slot: usize,
    badge: &'static str,
    poster: Asset,
    video: Asset,
}

const VIDEO_SOURCES: [VideoSourceMeta; 4] = [
    VideoSourceMeta {
        slot: 0,
        badge: "REEL-01 // NASA SVS",
        poster: MEDIA_STANDBY,
        video: VIDEO_NASA_SMOKE,
    },
    VideoSourceMeta {
        slot: 1,
        badge: "REEL-02 // USDA FIRE",
        poster: MEDIA_BAHAYA,
        video: VIDEO_FIRE,
    },
    VideoSourceMeta {
        slot: 2,
        badge: "REEL-03 // PIKA PLUME",
        poster: MEDIA_WASPADA,
        video: VIDEO_SMOKE,
    },
    VideoSourceMeta {
        slot: 3,
        badge: "REEL-04 // NOAA CIRA",
        poster: MEDIA_NORMAL,
        video: VIDEO_SAT_FIRE,
    },
];

#[derive(Clone, Copy, PartialEq)]
struct IntroCut {
    id: &'static str,
    pixel_num: &'static str,
    pixel_align: &'static str, // "left" | "right"
    video_slot: usize,
    start_sec: f32,
    end_sec: f32,
    kick: &'static str,   // "left" | "right" | "center"
    accent: &'static str, // "ember" | "amber" | "cyan" | "danger" | "yellow"
    slam: bool,
    duration_ticks: u32, // 250ms ticks
    vol_score: f32,
    vol_fire: f32,
    vol_crackle: f32,
    code: &'static str,
    title: &'static str,
    sub_caption: &'static str,
    hud_badge: &'static str,
}

const CUTS: [IntroCut; 14] = [
    IntroCut {
        id: "cut-01",
        pixel_num: "01",
        pixel_align: "left",
        video_slot: 1,
        start_sec: 0.4,
        end_sec: 2.0,
        kick: "left",
        accent: "ember",
        slam: false,
        duration_ticks: 4,
        vol_score: 0.62,
        vol_fire: 0.44,
        vol_crackle: 0.24,
        code: "BAB-01 // KRISIS",
        title: "TERBAKAR",
        sub_caption: "SETIAP KEMARAU, RIBUAN HEKTAR HUTAN & GAMBUT INDONESIA HANGUS.",
        hud_badge: "KRISIS KARHUTLA // DARURAT",
    },
    IntroCut {
        id: "cut-02",
        pixel_num: "02",
        pixel_align: "right",
        video_slot: 2,
        start_sec: 1.0,
        end_sec: 2.4,
        kick: "right",
        accent: "yellow",
        slam: true,
        duration_ticks: 2,
        vol_score: 0.62,
        vol_fire: 0.44,
        vol_crackle: 0.24,
        code: "SLAM-02 // BAWAH TANAH",
        title: "TAK TERLIHAT",
        sub_caption: "API GAMBUT MEMBARA DI BAWAH TANAH JAUH SEBELUM NYALA TAMPAK.",
        hud_badge: "API BAWAH GAMBUT",
    },
    IntroCut {
        id: "cut-03",
        pixel_num: "03",
        pixel_align: "left",
        video_slot: 2,
        start_sec: 1.4,
        end_sec: 3.2,
        kick: "right",
        accent: "amber",
        slam: false,
        duration_ticks: 4,
        vol_score: 0.62,
        vol_fire: 0.44,
        vol_crackle: 0.24,
        code: "BAB-03 // DAMPAK",
        title: "ASAP PEKAT",
        sub_caption: "PARTIKULAT PM2.5 & GAS BERACUN MENYELIMUTI DESA, SEKOLAH & BANDARA.",
        hud_badge: "ISPA • POLUSI EKSTREM",
    },
    IntroCut {
        id: "cut-04",
        pixel_num: "04",
        pixel_align: "right",
        video_slot: 0,
        start_sec: 8.5,
        end_sec: 10.5,
        kick: "left",
        accent: "cyan",
        slam: false,
        duration_ticks: 4,
        vol_score: 0.66,
        vol_fire: 0.32,
        vol_crackle: 0.18,
        code: "BAB-04 // SEBARAN",
        title: "MELUAS CEPAT",
        sub_caption: "ANGIN KEMARAU MEMBAWA KABUT LINTAS PROVINSI HINGGA NEGARA TETANGGA.",
        hud_badge: "KABUT LINTAS BATAS",
    },
    IntroCut {
        id: "cut-05",
        pixel_num: "05",
        pixel_align: "left",
        video_slot: 3,
        start_sec: 0.6,
        end_sec: 2.4,
        kick: "right",
        accent: "cyan",
        slam: false,
        duration_ticks: 3,
        vol_score: 0.66,
        vol_fire: 0.32,
        vol_crackle: 0.18,
        code: "BAB-05 // KETERLAMBATAN",
        title: "TERLAMBAT",
        sub_caption: "CITRA SATELIT BARU MENDETEKSI SAAT TITIK PANAS SUDAH TERLANJUR BESAR.",
        hud_badge: "JEDA DETEKSI SATELIT",
    },
    IntroCut {
        id: "cut-06",
        pixel_num: "06",
        pixel_align: "right",
        video_slot: 1,
        start_sec: 3.8,
        end_sec: 5.4,
        kick: "center",
        accent: "danger",
        slam: true,
        duration_ticks: 2,
        vol_score: 0.68,
        vol_fire: 0.46,
        vol_crackle: 0.26,
        code: "SLAM-06 // ESKALASI",
        title: "KRITIS",
        sub_caption: "SAAT ASAP TERLIHAT MATA, KOBARAN SUDAH SULIT DIKENDALIKAN.",
        hud_badge: "TITIK KRITIS // DARURAT",
    },
    IntroCut {
        id: "cut-07",
        pixel_num: "07",
        pixel_align: "left",
        video_slot: 1,
        start_sec: 4.6,
        end_sec: 6.4,
        kick: "left",
        accent: "ember",
        slam: false,
        duration_ticks: 4,
        vol_score: 0.68,
        vol_fire: 0.46,
        vol_crackle: 0.26,
        code: "BAB-07 // MEDAN",
        title: "BUTA LAPANGAN",
        sub_caption: "LAHAN GAMBUT TERPENCIL SULIT DIPANTAU MANUAL 24 JAM NONSTOP.",
        hud_badge: "BLANK SPOT PEMANTAUAN",
    },
    IntroCut {
        id: "cut-08",
        pixel_num: "08",
        pixel_align: "right",
        video_slot: 0,
        start_sec: 16.5,
        end_sec: 18.5,
        kick: "right",
        accent: "cyan",
        slam: false,
        duration_ticks: 4,
        vol_score: 0.68,
        vol_fire: 0.46,
        vol_crackle: 0.26,
        code: "BAB-08 // GANGGUAN",
        title: "ALARM PALSU",
        sub_caption: "DEBU BIASA & PERUBAHAN SUHU SERING MENGECOH PEMANTAUAN KONVENSIONAL.",
        hud_badge: "DEBU BIASA VS ASAP API",
    },
    IntroCut {
        id: "cut-09",
        pixel_num: "09",
        pixel_align: "left",
        video_slot: 2,
        start_sec: 5.4,
        end_sec: 7.4,
        kick: "left",
        accent: "yellow",
        slam: false,
        duration_ticks: 3,
        vol_score: 0.68,
        vol_fire: 0.46,
        vol_crackle: 0.26,
        code: "BAB-09 // WAKTU",
        title: "DETIK BERHARGA",
        sub_caption: "JEDA ANTARA BARA AWAL DAN KEBAKARAN BESAR HANYA HITUNGAN MENIT.",
        hud_badge: "JENDELA WAKTU SEMPIT",
    },
    IntroCut {
        id: "cut-10",
        pixel_num: "10",
        pixel_align: "right",
        video_slot: 3,
        start_sec: 5.8,
        end_sec: 7.8,
        kick: "right",
        accent: "cyan",
        slam: false,
        duration_ticks: 4,
        vol_score: 0.72,
        vol_fire: 0.36,
        vol_crackle: 0.22,
        code: "BAB-10 // REAKTIF",
        title: "TANPA PERINGATAN",
        sub_caption: "TANPA PREDIKSI DINI, PETUGAS & WARGA SELALU TERTINGGAL SATU LANGKAH.",
        hud_badge: "REAKTIF ≠ PREVENTIF",
    },
    IntroCut {
        id: "cut-11",
        pixel_num: "11",
        pixel_align: "left",
        video_slot: 0,
        start_sec: 28.0,
        end_sec: 30.0,
        kick: "center",
        accent: "cyan",
        slam: true,
        duration_ticks: 2,
        vol_score: 0.72,
        vol_fire: 0.36,
        vol_crackle: 0.22,
        code: "SLAM-11 // URGENSI",
        title: "HARUS DINI",
        sub_caption: "KITA BUTUH MATA & PERINGATAN SEBELUM API MEMBESAR.",
        hud_badge: "PERINGATAN SEJAK AWAL",
    },
    IntroCut {
        id: "cut-12",
        pixel_num: "12",
        pixel_align: "right",
        video_slot: 0,
        start_sec: 29.2,
        end_sec: 31.6,
        kick: "left",
        accent: "yellow",
        slam: false,
        duration_ticks: 4,
        vol_score: 0.72,
        vol_fire: 0.36,
        vol_crackle: 0.22,
        code: "BAB-12 // HARAPAN",
        title: "SATU MENIT AWAL",
        sub_caption: "MENDETEKSI ASAP SEJAK AWAL BERARTI MENYELAMATKAN RIBUAN HEKTAR KANOPI.",
        hud_badge: "SELAMATKAN KANOPI",
    },
    IntroCut {
        id: "cut-13",
        pixel_num: "13",
        pixel_align: "left",
        video_slot: 2,
        start_sec: 10.8,
        end_sec: 12.6,
        kick: "right",
        accent: "danger",
        slam: false,
        duration_ticks: 3,
        vol_score: 0.72,
        vol_fire: 0.36,
        vol_crackle: 0.22,
        code: "BAB-13 // KETAHANAN",
        title: "TAK BOLEH PUTUS",
        sub_caption: "SISTEM PERINGATAN DINI HARUS TETAP SIAGA BAHKAN SAAT MEDAN EKSTREM.",
        hud_badge: "SIAGA TANPA HENTI",
    },
    IntroCut {
        id: "cut-14",
        pixel_num: "14",
        pixel_align: "right",
        video_slot: 1,
        start_sec: 8.6,
        end_sec: 10.9,
        kick: "center",
        accent: "yellow",
        slam: false,
        duration_ticks: 14,
        vol_score: 0.78,
        vol_fire: 0.52,
        vol_crackle: 0.36,
        code: "BAB-14 // JAWABAN",
        title: "KARHUTLA",
        sub_caption: "MENJAWAB KRISIS KEBAKARAN HUTAN DENGAN DETEKSI & PREDIKSI DINI.",
        hud_badge: "BUKA COMMAND HUB 4-LAYAR",
    },
];

pub const SINGLETON_AUDIO_MGR_JS: &str = r#"
window.__karhutlaEnsureAudioMgr = window.__karhutlaEnsureAudioMgr || function() {
    if (window.__karhutlaAudioMgr) return window.__karhutlaAudioMgr;

    const stems = { score: null, fire: null, crackle: null };
    const gains = { score: null, fire: null, crackle: null };
    const stemKeys = ['score', 'fire', 'crackle'];
    let ctx = null;
    let ctxCount = 0;
    let analyser = null;
    let freqBins = null;
    let owner = 'none';
    let muted = false;
    let playing = false;
    let opGen = 0;
    const curVols = [0, 0, 0];

    function clamp01(v) {
        return Math.max(0, Math.min(1, Number.isFinite(v) ? v : 0));
    }

    function waitBrief(p, ms) {
        if (!p || typeof p.then !== 'function') return Promise.resolve();
        return Promise.race([
            p.catch(() => {}),
            new Promise((resolve) => setTimeout(resolve, ms))
        ]);
    }

    function forceMuteVideo(v) {
        if (!v) return;
        v.muted = true;
        v.defaultMuted = true;
        if (v.volume !== 0) v.volume = 0;
        if (!v.__karhutlaMuteGuard) {
            v.__karhutlaMuteGuard = true;
            v.addEventListener('volumechange', () => {
                if (!v.muted) v.muted = true;
                if (!v.defaultMuted) v.defaultMuted = true;
                if (v.volume !== 0) v.volume = 0;
            }, { passive: true });
        }
    }

    function muteBgVideos(container, autoPlay) {
        const scope = container || document;
        scope.querySelectorAll('.intro-single-video, .hub-screen-vid').forEach((v) => {
            forceMuteVideo(v);
            if (autoPlay && v.paused) {
                v.play().catch(() => {});
            }
        });
    }

    function makeEl(url) {
        const a = new Audio(url);
        a.loop = true;
        a.preload = 'auto';
        a.volume = 1.0;
        return a;
    }

    function ensureStems(urls) {
        if (!stems.score && urls && urls.score) stems.score = makeEl(urls.score);
        if (!stems.fire && urls && urls.fire) stems.fire = makeEl(urls.fire);
        if (!stems.crackle && urls && urls.crackle) stems.crackle = makeEl(urls.crackle);
    }

    function ensureAnalyser() {
        const AC = window.AudioContext || window.webkitAudioContext;
        if (!AC) return;
        try {
            if (!ctx) {
                ctx = new AC();
                ctxCount++;
                analyser = ctx.createAnalyser();
                analyser.fftSize = 32;
                analyser.smoothingTimeConstant = 0.72;
                freqBins = new Uint8Array(analyser.frequencyBinCount);
                analyser.connect(ctx.destination);
            }
            stemKeys.forEach((key) => {
                const el = stems[key];
                if (el && !el.__karhutlaConnected) {
                    el.__karhutlaConnected = true;
                    el.muted = false;
                    el.volume = 1.0;
                    const src = ctx.createMediaElementSource(el);
                    const gainNode = ctx.createGain();
                    gainNode.gain.value = 0;
                    src.connect(gainNode);
                    gainNode.connect(analyser);
                    gains[key] = gainNode;
                }
            });
        } catch (_) {}
    }

    function applyGainTarget(idx, targetVal, tauSec) {
        const key = stemKeys[idx];
        const el = stems[key];
        const val = clamp01(targetVal);
        curVols[idx] = val;
        if (!el) return;
        const g = gains[key];
        if (ctx && g) {
            el.muted = false;
            if (el.volume !== 1.0) el.volume = 1.0;
            const now = ctx.currentTime;
            g.gain.cancelScheduledValues(now);
            if (tauSec <= 0) {
                g.gain.setValueAtTime(val, now);
            } else {
                g.gain.setTargetAtTime(val, now, tauSec);
            }
        } else {
            el.muted = false;
            el.volume = val;
        }
    }

    function pauseAllStems() {
        stemKeys.forEach((key, idx) => {
            curVols[idx] = 0;
            const g = gains[key];
            if (ctx && g) {
                try {
                    const now = ctx.currentTime;
                    g.gain.cancelScheduledValues(now);
                    g.gain.setValueAtTime(0, now);
                } catch (_) {}
            }
            const el = stems[key];
            if (el) {
                try {
                    el.pause();
                    if (!gains[key]) el.volume = 0;
                } catch (_) {}
            }
        });
        document.querySelectorAll('audio').forEach((el) => {
            try { el.pause(); } catch (_) {}
        });
    }

    function stopAll() {
        opGen++;
        owner = 'none';
        playing = false;
        pauseAllStems();
    }

    async function startIntro(urls, targets) {
        const myGen = ++opGen;
        ensureStems(urls);
        ensureAnalyser();
        const resumeP = (ctx && ctx.state !== 'running') ? ctx.resume() : null;
        owner = 'intro';
        muted = false;
        const t = targets || [0.62, 0.44, 0.24];
        const playPromises = stemKeys.map((key, i) => {
            const el = stems[key];
            if (!el) return Promise.resolve();
            try {
                applyGainTarget(i, t[i] || 0, 0.25);
                return el.play();
            } catch (_) {
                return Promise.resolve();
            }
        });

        await Promise.all([waitBrief(resumeP, 180), Promise.allSettled(playPromises)]);

        if (myGen !== opGen || owner !== 'intro' || muted) {
            if (myGen === opGen) stopAll();
            return { active: false, muted, owner: 'none' };
        }

        const ctxReady = !ctx || ctx.state === 'running';
        const anyPlaying = stemKeys.some((k) => stems[k] && !stems[k].paused);
        if (!ctxReady || !anyPlaying) {
            owner = 'none';
            playing = false;
            pauseAllStems();
            return { active: false, muted: false, owner: 'none' };
        }

        for (let i = 0; i < stemKeys.length; i++) {
            applyGainTarget(i, t[i] || 0, 0.15);
        }
        playing = true;
        return { active: true, muted: false, owner: 'intro' };
    }

    async function toggleIntro(urls, targets) {
        if (owner === 'intro' && playing && !muted) {
            muted = true;
            stopAll();
            return { active: false, muted: true, owner: 'none' };
        }
        muted = false;
        return await startIntro(urls, targets);
    }

    async function toggleHub(scoreUrl) {
        if (owner === 'hub' && playing && !muted) {
            muted = true;
            stopAll();
            return { active: false, muted: true, owner: 'none' };
        }
        stopAll();
        const myGen = ++opGen;
        ensureStems({ score: scoreUrl });
        ensureAnalyser();
        const resumeP = (ctx && ctx.state !== 'running') ? ctx.resume() : null;
        owner = 'hub';
        muted = false;
        if (!stems.score) {
            owner = 'none';
            return { active: false, muted: true, owner: 'none' };
        }
        applyGainTarget(0, 0.26, 0.25);
        applyGainTarget(1, 0, 0);
        applyGainTarget(2, 0, 0);
        let playP = null;
        try {
            playP = stems.score.play();
        } catch (_) {}

        await Promise.all([waitBrief(resumeP, 180), waitBrief(playP, 180)]);

        if (myGen !== opGen || owner !== 'hub' || muted) {
            if (myGen === opGen) stopAll();
            return { active: false, muted, owner: 'none' };
        }

        const ctxReady = !ctx || ctx.state === 'running';
        if (!ctxReady || stems.score.paused) {
            owner = 'none';
            playing = false;
            pauseAllStems();
            return { active: false, muted: false, owner: 'none' };
        }

        applyGainTarget(0, 0.26, 0.15);
        playing = true;
        return { active: true, muted: false, owner: 'hub' };
    }

    function setIntroTargets(targets) {
        if (owner !== 'intro' || !playing || muted || !targets) return;
        for (let i = 0; i < stemKeys.length; i++) {
            applyGainTarget(i, targets[i], 0.45);
        }
    }

    function updateIntroVolumes(_targets, _dt) {
        // Volume smoothing is handled sample-accurately by GainNode.setTargetAtTime on cut transitions.
    }

    function fillVu(arr) {
        if (!analyser || !freqBins || !playing || muted) return false;
        analyser.getByteFrequencyData(freqBins);
        for (let i = 0; i < arr.length; i++) {
            arr[i] = freqBins[Math.min(i * 2, freqBins.length - 1)] || 0;
        }
        return true;
    }

    function debugState() {
        const list = [
            ['intro-aud-score', stems.score],
            ['intro-aud-fire', stems.fire],
            ['intro-aud-crackle', stems.crackle]
        ];
        const activeCount = list.filter(([, el]) => el && !el.paused).length;
        const unmutedBgVideos = [...document.querySelectorAll('.intro-single-video, .hub-screen-vid')]
            .filter((v) => !v.muted || v.volume > 0).length;
        let vuPeak = 0;
        if (analyser && freqBins && playing && !muted) {
            analyser.getByteFrequencyData(freqBins);
            for (let i = 0; i < freqBins.length; i++) {
                if (freqBins[i] > vuPeak) vuPeak = freqBins[i];
            }
        }
        return {
            owner,
            playing,
            muted,
            ctxCount,
            ctxState: ctx ? ctx.state : 'none',
            activeStemsCount: activeCount,
            unmutedBgVideos,
            vuPeak,
            stems: list.map(([id, el], idx) => el ? ({
                id,
                paused: el.paused,
                readyState: el.readyState,
                duration: Number.isFinite(el.duration) ? Number(el.duration.toFixed(1)) : 0,
                volume: Number(curVols[idx].toFixed(2))
            }) : null).filter(Boolean)
        };
    }

    window.__karhutlaAudioMgr = {
        ensureStems,
        muteBgVideos,
        stopAll,
        startIntro,
        toggleIntro,
        toggleHub,
        setIntroTargets,
        updateIntroVolumes,
        fillVu,
        debugState,
        isIntroActive: () => owner === 'intro' && playing && !muted && [stems.score, stems.fire, stems.crackle].some((el) => el && !el.paused),
        isHubActive: () => owner === 'hub' && playing && !muted && stems.score && !stems.score.paused,
        isMuted: () => muted
    };
    return window.__karhutlaAudioMgr;
};
"#;

#[component]
pub fn IntroReel() -> Element {
    let mut view = use_context::<Signal<AppView>>();
    let mut state = use_context::<Signal<AppState>>();

    let mut cut_idx = use_signal(|| 0usize);
    let mut auto_play = use_signal(|| true);
    let mut audio_unlocked = use_signal(|| false);
    let mut audio_muted = use_signal(|| false);
    let mut ticks_250ms = use_signal(|| 0u32);
    let mut beat_ticks = use_signal(|| 0u32);

    use_drop(move || {
        let _ = dioxus::document::eval("window.__karhutlaAudioMgr?.stopAll()");
    });

    use_hook(move || {
        // 4Hz (250ms) rapid documentary cut scheduler
        spawn(async move {
            loop {
                sleep_ms(250).await;
                let t = ticks_250ms.peek().saturating_add(1);
                ticks_250ms.set(t);
                if *auto_play.peek() {
                    let bt = beat_ticks.peek().saturating_add(1);
                    let cur = *cut_idx.peek() % CUTS.len();
                    if bt >= CUTS[cur].duration_ticks {
                        beat_ticks.set(0);
                        cut_idx.set((cur + 1) % CUTS.len());
                    } else {
                        beat_ticks.set(bt);
                    }
                }
            }
        });

        // Singleton 3-Stem Real Audio Mashup + Video Deck + Canvas FX
        spawn(async move {
            let script = format!(
                "{}\n{}",
                SINGLETON_AUDIO_MGR_JS,
                r#"
                (function() {
                    const mgr = window.__karhutlaEnsureAudioMgr();
                    const canvas = document.getElementById('intro-fx-canvas');
                    const root = document.querySelector('.intro-cinema');
                    if (!canvas || !root || canvas.__karhutlaIntroMounted) return;
                    canvas.__karhutlaIntroMounted = true;

                    function getUrls() {
                        return {
                            score: root.getAttribute('data-aud-score') || '',
                            fire: root.getAttribute('data-aud-fire') || '',
                            crackle: root.getAttribute('data-aud-crackle') || ''
                        };
                    }

                    function readTargets() {
                        const s = parseFloat(root.getAttribute('data-v-score') || '0.6');
                        const f = parseFloat(root.getAttribute('data-v-fire') || '0.6');
                        const c = parseFloat(root.getAttribute('data-v-crackle') || '0.5');
                        return [
                            Number.isFinite(s) ? s : 0.6,
                            Number.isFinite(f) ? f : 0.6,
                            Number.isFinite(c) ? c : 0.5
                        ];
                    }

                    function syncAudioState(st) {
                        dioxus.send('AudioSync:' + (st.active ? '1' : '0') + ':' + (st.muted ? '1' : '0'));
                    }

                    // Ensure previous owner audio stops strictly and mute all background videos BEFORE starting
                    mgr.stopAll();
                    mgr.muteBgVideos(root, true);
                    mgr.ensureStems(getUrls());
                    if (!window.__karhutlaIntroMutedByUser) {
                        mgr.startIntro(getUrls(), readTargets()).then(syncAudioState);
                    } else {
                        syncAudioState({ active: false, muted: true });
                    }

                    const audioBtn = document.getElementById('btn-intro-audio');
                    if (audioBtn && !audioBtn.__karhutlaBound) {
                        audioBtn.__karhutlaBound = true;
                        audioBtn.addEventListener('click', (e) => {
                            e.stopPropagation();
                            mgr.toggleIntro(getUrls(), readTargets()).then((st) => {
                                window.__karhutlaIntroMutedByUser = !!st.muted;
                                syncAudioState(st);
                            });
                        });
                    }

                    function tryAutoUnlock(ev) {
                        if (ev && ev.target && ev.target.closest && ev.target.closest('#btn-intro-audio')) return;
                        if (window.__karhutlaIntroMutedByUser || mgr.isMuted()) return;
                        if (!mgr.isIntroActive()) {
                            mgr.startIntro(getUrls(), readTargets()).then(syncAudioState);
                        }
                    }

                    // Always bind mutable active handler so stale unmounted closures NEVER fire!
                    window.__karhutlaIntroKeyFn = (e) => {
                        if (!document.querySelector('.intro-cinema')) return;
                        tryAutoUnlock(e);
                        if (e.key === 'ArrowRight' || e.key === 'ArrowLeft' || e.key === 'Enter' || e.key === ' ') {
                            e.preventDefault();
                            dioxus.send(e.key);
                        }
                    };
                    if (!window.__karhutlaIntroKeyBound) {
                        window.__karhutlaIntroKeyBound = true;
                        document.addEventListener('keydown', (e) => {
                            window.__karhutlaIntroKeyFn && window.__karhutlaIntroKeyFn(e);
                        });
                    }

                    const ctxCanvas = canvas.getContext('2d');
                    const reduced = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
                    let w = 1280, h = 768, dpr = Math.min(window.devicePixelRatio || 1, 2);

                    function resize() {
                        w = root.clientWidth || window.innerWidth || 1280;
                        h = root.clientHeight || window.innerHeight || 768;
                        dpr = Math.min(window.devicePixelRatio || 1, 2);
                        canvas.width = Math.round(w * dpr);
                        canvas.height = Math.round(h * dpr);
                        ctxCanvas.setTransform(dpr, 0, 0, dpr, 0, 0);
                    }
                    resize();
                    window.addEventListener('resize', resize, { passive: true });

                    const trail = [];
                    const embers = Array.from({ length: 44 }, (_, i) => ({
                        x: ((i * 79) % 100) / 100,
                        y: ((i * 43) % 100) / 100,
                        vy: 0.22 + (i % 6) * 0.06,
                        r: 1.3 + (i % 3) * 0.85,
                        phase: i * 0.63,
                        kind: i % 3
                    }));
                    const vuLevels = [0, 0, 0, 0, 0];

                    let lastCut = '';
                    let spliceFlash = 0.24;
                    let slashSide = 1;
                    let wheelLock = 0;
                    let targetMx = 0, targetMy = 0;
                    let curMx = 0, curMy = 0;
                    let lastSliceCheck = 0;

                    function clampSeek(vid, start, end) {
                        const dur = Number.isFinite(vid.duration) && vid.duration > 0 ? vid.duration : Math.max(end, start + 1);
                        return Math.min(start, Math.max(0, dur - 0.45));
                    }

                    function syncVideoDeck(forceSeek) {
                        mgr.muteBgVideos(root, false);
                        const activeSlot = root.getAttribute('data-active-slot') || '0';
                        const start = parseFloat(root.getAttribute('data-start') || '0');
                        const end = parseFloat(root.getAttribute('data-end') || '10');
                        const nextSlot = root.getAttribute('data-next-slot') || '';
                        const nextStart = parseFloat(root.getAttribute('data-next-start') || '0');

                        const layers = root.querySelectorAll('.intro-video-layer');
                        layers.forEach((layer) => {
                            const vid = layer.querySelector('video');
                            if (!vid) return;
                            vid.muted = true;
                            vid.defaultMuted = true;
                            vid.volume = 0;
                            const slot = layer.getAttribute('data-slot') || '';

                            if (!vid.__karhutlaMetaBound) {
                                vid.__karhutlaMetaBound = true;
                                vid.addEventListener('loadedmetadata', () => {
                                    vid.muted = true;
                                    vid.defaultMuted = true;
                                    vid.volume = 0;
                                    const s = layer.getAttribute('data-slot') === (root.getAttribute('data-active-slot') || '')
                                        ? parseFloat(root.getAttribute('data-start') || '0')
                                        : parseFloat(root.getAttribute('data-next-start') || '0');
                                    try {
                                        vid.currentTime = clampSeek(vid, s, s + 2);
                                        vid.play().catch(() => {});
                                    } catch (_) {}
                                }, { passive: true });
                            }

                            if (slot === activeSlot) {
                                if (forceSeek && vid.readyState >= 1) {
                                    try {
                                        vid.muted = true;
                                        vid.volume = 0;
                                        vid.currentTime = clampSeek(vid, start, end);
                                        if (vid.paused) vid.play().catch(() => {});
                                    } catch (_) {}
                                } else if (!vid.paused && vid.readyState >= 2) {
                                    const safeEnd = Number.isFinite(vid.duration) && vid.duration > 0
                                        ? Math.min(end, vid.duration - 0.15)
                                        : end;
                                    if (vid.currentTime >= safeEnd || vid.currentTime < start - 0.35) {
                                        try {
                                            vid.muted = true;
                                            vid.volume = 0;
                                            vid.currentTime = clampSeek(vid, start, end);
                                        } catch (_) {}
                                    }
                                }
                            } else if (forceSeek && slot === nextSlot && vid.readyState >= 1) {
                                try {
                                    vid.muted = true;
                                    vid.volume = 0;
                                    vid.currentTime = clampSeek(vid, nextStart, nextStart + 2);
                                    if (vid.paused) vid.play().catch(() => {});
                                } catch (_) {}
                            }
                        });
                    }

                    function addTrail(clientX, clientY) {
                        const rect = root.getBoundingClientRect();
                        const px = clientX - rect.left;
                        const py = clientY - rect.top;
                        trail.push({ x: px, y: py, life: 1.0 });
                        if (trail.length > 36) trail.shift();
                        if (rect.width > 0 && rect.height > 0) {
                            targetMx = Math.max(-1, Math.min(1, ((px / rect.width) - 0.5) * 2));
                            targetMy = Math.max(-1, Math.min(1, ((py / rect.height) - 0.5) * 2));
                        }
                    }

                    root.addEventListener('pointermove', (e) => addTrail(e.clientX, e.clientY), { passive: true });
                    root.addEventListener('pointerdown', (e) => {
                        tryAutoUnlock(e);
                        addTrail(e.clientX, e.clientY);
                    }, { passive: true });

                    root.addEventListener('wheel', (e) => {
                        tryAutoUnlock(e);
                        const now = performance.now();
                        if (now - wheelLock < 180) return;
                        if (Math.abs(e.deltaY) < 12 && Math.abs(e.deltaX) < 12) return;
                        wheelLock = now;
                        dioxus.send((e.deltaY + e.deltaX) >= 0 ? 'WheelNext' : 'WheelPrev');
                    }, { passive: true });

                    let prev = performance.now();
                    let scanY = 0;

                    function drawNeonRibbons(nowSec, isFinale) {
                        ctxCanvas.save();
                        const cx = w * 0.5;
                        const cy = h * 0.5;
                        const sway = Math.sin(nowSec * 2.1) * 22;
                        const sway2 = Math.cos(nowSec * 2.5) * 18;

                        ctxCanvas.beginPath();
                        ctxCanvas.moveTo(cx - w * 0.34, cy + h * 0.16 - sway);
                        ctxCanvas.bezierCurveTo(
                            cx - w * 0.08, cy - h * 0.24 + sway2,
                            cx + w * 0.14, cy + h * 0.22 - sway,
                            cx + w * 0.34, cy - h * 0.16 + sway2
                        );
                        ctxCanvas.shadowColor = 'rgba(56, 242, 255, 0.75)';
                        ctxCanvas.shadowBlur = 14;
                        ctxCanvas.strokeStyle = 'rgba(56, 242, 255, 0.78)';
                        ctxCanvas.lineWidth = Math.max(3, Math.min(7, w * 0.0055));
                        ctxCanvas.lineCap = 'round';
                        ctxCanvas.stroke();

                        ctxCanvas.beginPath();
                        ctxCanvas.moveTo(cx - w * 0.30, cy - h * 0.22 + sway2);
                        ctxCanvas.bezierCurveTo(
                            cx - w * 0.05, cy - h * 0.04 - sway,
                            cx - w * 0.28, cy + h * 0.18 + sway,
                            cx + w * 0.28, cy + h * 0.18 - sway2
                        );
                        ctxCanvas.shadowColor = 'rgba(255, 46, 56, 0.8)';
                        ctxCanvas.shadowBlur = 14;
                        ctxCanvas.strokeStyle = 'rgba(255, 51, 82, 0.82)';
                        ctxCanvas.lineWidth = Math.max(4, Math.min(10, w * 0.0075));
                        ctxCanvas.stroke();

                        ctxCanvas.beginPath();
                        if (isFinale) {
                            ctxCanvas.moveTo(cx + w * 0.24, cy - h * 0.20 + sway);
                            ctxCanvas.bezierCurveTo(cx + w * 0.38, cy + sway2, cx + w * 0.16, cy + h * 0.22, cx - w * 0.30, cy + h * 0.16 - sway);
                        } else {
                            ctxCanvas.moveTo(cx + w * 0.18, cy - h * 0.24 - sway);
                            ctxCanvas.bezierCurveTo(cx - w * 0.14, cy - h * 0.10, cx + w * 0.14, cy + sway, cx - w * 0.26, cy + h * 0.20 - sway2);
                        }
                        ctxCanvas.shadowColor = 'rgba(245, 217, 10, 0.88)';
                        ctxCanvas.shadowBlur = 18;
                        ctxCanvas.strokeStyle = '#f5d90a';
                        ctxCanvas.lineWidth = Math.max(5, Math.min(11, w * 0.009));
                        ctxCanvas.stroke();
                        ctxCanvas.restore();
                    }

                    syncVideoDeck(true);
                    lastCut = root.getAttribute('data-cut') || '';

                    function frame(now) {
                        if (!document.body.contains(canvas)) {
                            window.removeEventListener('resize', resize);
                            mgr.stopAll();
                            return;
                        }
                        const dt = Math.min(0.05, Math.max(0.004, (now - prev) / 1000));
                        prev = now;
                        const nowSec = now / 1000;

                        const curCut = root.getAttribute('data-cut') || '';
                        if (curCut !== lastCut) {
                            lastCut = curCut;
                            spliceFlash = 0.24;
                            slashSide *= -1;
                            syncVideoDeck(true);
                            mgr.setIntroTargets(readTargets());
                        } else if (now - lastSliceCheck >= 95) {
                            lastSliceCheck = now;
                            syncVideoDeck(false);
                        }

                        const vuNodes = root.querySelectorAll('.intro-hud-tc .vu-bars span');
                        if (vuNodes.length === 5 && mgr.fillVu(vuLevels)) {
                            for (let i = 0; i < 5; i++) {
                                const sc = Math.max(0.24, Math.min(1.0, vuLevels[i] / 205));
                                vuNodes[i].style.transform = `scaleY(${sc.toFixed(2)})`;
                            }
                        }

                        const stage = root.querySelector('.intro-single-stage');
                        curMx += (targetMx - curMx) * Math.min(1, dt * 8);
                        curMy += (targetMy - curMy) * Math.min(1, dt * 8);
                        if (stage && !reduced) {
                            stage.style.setProperty('--mx', curMx.toFixed(3));
                            stage.style.setProperty('--my', curMy.toFixed(3));
                        }

                        ctxCanvas.clearRect(0, 0, w, h);

                        const isLight = document.documentElement.getAttribute('data-theme') === 'light';
                        if (!isLight) {
                            if (curCut === 'cut-01' || curCut === 'cut-06' || curCut === 'cut-11' || curCut === 'cut-14') {
                                drawNeonRibbons(nowSec, curCut === 'cut-14');
                            }

                            ctxCanvas.save();
                            for (let i = 0; i < embers.length; i++) {
                                const e = embers[i];
                                e.y -= e.vy * dt;
                                if (e.y < -0.04) e.y = 1.04;
                                const ex = (e.x * w) + Math.sin(nowSec * 2.1 + e.phase) * 18;
                                const ey = e.y * h;
                                ctxCanvas.fillStyle = e.kind === 0
                                    ? 'rgba(245, 217, 10, 0.85)'
                                    : (e.kind === 1 ? 'rgba(255, 92, 53, 0.78)' : 'rgba(56, 242, 255, 0.72)');
                                ctxCanvas.fillRect(ex, ey, e.r * 1.6, e.r * 1.6);
                            }
                            ctxCanvas.restore();

                            scanY = (scanY + dt * 96) % h;
                            ctxCanvas.fillStyle = 'rgba(56, 242, 255, 0.05)';
                            ctxCanvas.fillRect(0, scanY, w, 14);

                            if (spliceFlash > 0) {
                                spliceFlash -= dt;
                                const p = Math.max(0, Math.min(1, spliceFlash / 0.24));
                                ctxCanvas.save();
                                ctxCanvas.fillStyle = `rgba(255, 255, 255, ${(p * 0.22).toFixed(3)})`;
                                ctxCanvas.fillRect(0, 0, w, h);

                                for (let k = 0; k < 4; k++) {
                                    const ry = ((Math.sin(nowSec * 120 + k * 2.1) * 0.5 + 0.5) * h * 0.86);
                                    ctxCanvas.fillStyle = k % 2 === 0
                                        ? `rgba(56, 242, 255, ${(p * 0.65).toFixed(3)})`
                                        : `rgba(255, 51, 82, ${(p * 0.65).toFixed(3)})`;
                                    ctxCanvas.fillRect(0, ry, w, 4 + k);
                                }

                                ctxCanvas.beginPath();
                                if (slashSide > 0) {
                                    ctxCanvas.moveTo(w * 0.14, h * 0.82);
                                    ctxCanvas.lineTo(w * 0.86, h * 0.18);
                                } else {
                                    ctxCanvas.moveTo(w * 0.14, h * 0.18);
                                    ctxCanvas.lineTo(w * 0.86, h * 0.82);
                                }
                                ctxCanvas.shadowColor = '#f5d90a';
                                ctxCanvas.shadowBlur = 18;
                                ctxCanvas.strokeStyle = `rgba(245, 217, 10, ${(p * 0.88).toFixed(3)})`;
                                ctxCanvas.lineWidth = 4 * p + 1;
                                ctxCanvas.stroke();

                                ctxCanvas.beginPath();
                                ctxCanvas.arc(w * 0.5, h * 0.5, (1.15 - p) * Math.min(w, h) * 0.42, 0, Math.PI * 2);
                                ctxCanvas.strokeStyle = `rgba(56, 242, 255, ${(p * 0.55).toFixed(3)})`;
                                ctxCanvas.lineWidth = 2.5;
                                ctxCanvas.stroke();
                                ctxCanvas.restore();
                            }

                            if (trail.length > 1) {
                                ctxCanvas.save();
                                for (let i = 1; i < trail.length; i++) {
                                    const p0 = trail[i - 1], p1 = trail[i];
                                    p0.life -= dt * 1.45;
                                    if (p0.life <= 0) continue;
                                    ctxCanvas.beginPath();
                                    ctxCanvas.moveTo(p0.x, p0.y);
                                    ctxCanvas.lineTo(p1.x, p1.y);
                                    const col = i % 3 === 0
                                        ? `rgba(245, 217, 10, ${Math.max(0, p0.life * 0.9)})`
                                        : (i % 3 === 1
                                            ? `rgba(56, 242, 255, ${Math.max(0, p0.life * 0.85)})`
                                            : `rgba(255, 92, 53, ${Math.max(0, p0.life * 0.85)})`);
                                    ctxCanvas.strokeStyle = col;
                                    ctxCanvas.lineWidth = Math.max(2, p0.life * 8);
                                    ctxCanvas.lineCap = 'round';
                                    ctxCanvas.stroke();
                                }
                                while (trail.length > 0 && trail[0].life <= 0) trail.shift();
                                ctxCanvas.restore();
                            }
                        }

                        if (!reduced) {
                            requestAnimationFrame(frame);
                        }
                    }

                    requestAnimationFrame(frame);
                })()
                "#
            );
            let mut eval = dioxus::document::eval(&script);

            while let Ok(msg) = eval.recv::<String>().await {
                if *view.peek() != AppView::Intro {
                    continue;
                }
                if let Some(rest) = msg.strip_prefix("AudioSync:") {
                    let mut parts = rest.split(':');
                    let act = parts.next() == Some("1");
                    let mutd = parts.next() == Some("1");
                    audio_unlocked.set(act || mutd);
                    audio_muted.set(mutd);
                    continue;
                }
                match msg.as_str() {
                    "ArrowRight" | "WheelNext" => {
                        let next = (*cut_idx.peek() + 1) % CUTS.len();
                        cut_idx.set(next);
                        beat_ticks.set(0);
                        auto_play.set(false);
                    }
                    "ArrowLeft" | "WheelPrev" => {
                        let cur = *cut_idx.peek();
                        let prev = if cur == 0 { CUTS.len() - 1 } else { cur - 1 };
                        cut_idx.set(prev);
                        beat_ticks.set(0);
                        auto_play.set(false);
                    }
                    " " => {
                        let next = !*auto_play.peek();
                        auto_play.set(next);
                    }
                    "Enter" => view.set(AppView::Home),
                    _ => {}
                }
            }
        });
    });

    let cur_i = cut_idx() % CUTS.len();
    let next_i = (cur_i + 1) % CUTS.len();
    let cut = CUTS[cur_i];
    let next_cut = CUTS[next_i];
    let tk = ticks_250ms();
    let total_s = (tk / 4) + 97;
    let mm = (total_s / 60) % 60;
    let ss = total_s % 60;
    let ff = (tk % 4) * 6;
    let tc = format!("00:{mm:02}:{ss:02}:{ff:02}");
    let is_paused = !auto_play();

    let is_unlocked = audio_unlocked();
    let is_muted = audio_muted();
    let audio_active = is_unlocked && !is_muted;
    let needs_unlock = !is_unlocked && !is_muted;
    let audio_lbl = if is_muted {
        "🔇 AUDIO OFF"
    } else if audio_active {
        "🔊 AUDIO ON"
    } else {
        "🔊 NYALAKAN AUDIO"
    };

    let beat_pct = ((beat_ticks() + 1) as f64 / (cut.duration_ticks.max(1) as f64) * 100.0)
        .clamp(6.0, 100.0);
    let active_src = VIDEO_SOURCES[cut.video_slot];

    let ticker_copy = format!(
        "DOKUMENTER KRISIS KARHUTLA // BAB {:02}/14 // {} // {} // {} //",
        cur_i + 1,
        cut.code,
        active_src.badge,
        cut.hud_badge
    );

    rsx! {
        div {
            class: "intro-cinema intro-single-cinema",
            "data-cut": "{cut.id}",
            "data-accent": "{cut.accent}",
            "data-slam": if cut.slam { "true" } else { "false" },
            "data-active-slot": "{cut.video_slot}",
            "data-start": format!("{:.1}", cut.start_sec),
            "data-end": format!("{:.1}", cut.end_sec),
            "data-next-slot": "{next_cut.video_slot}",
            "data-next-start": format!("{:.1}", next_cut.start_sec),
            "data-v-score": format!("{:.2}", cut.vol_score),
            "data-v-fire": format!("{:.2}", cut.vol_fire),
            "data-v-crackle": format!("{:.2}", cut.vol_crackle),
            "data-aud-score": "{AUDIO_DARK_SCORE}",
            "data-aud-fire": "{AUDIO_FIRE_ROAR}",
            "data-aud-crackle": "{AUDIO_GRASS_CRACKLE}",

            // Single Full-Viewport Layered Video Stage + Camera Kick
            div { class: "intro-single-bg", "data-kick": "{cut.kick}", "aria-hidden": "true",
                img {
                    class: "intro-single-poster",
                    src: active_src.poster,
                    alt: "{cut.title}",
                }
                for src in VIDEO_SOURCES.iter() {
                    div {
                        key: "single-vid-{src.slot}",
                        class: "intro-video-layer",
                        "data-slot": "{src.slot}",
                        "data-active": if src.slot == cut.video_slot { "true" } else { "false" },
                        video {
                            class: "intro-single-video",
                            src: src.video,
                            poster: src.poster,
                            r#loop: true,
                            muted: true,
                            playsinline: true,
                            preload: "auto",
                        }
                    }
                }
                div { class: "intro-single-vignette" }
            }

            // Keyed Flash Burst Overlay + Color-Slam Flood Backdrop
            div {
                key: "burst-{cut.id}",
                class: "intro-cut-flash-burst",
                "data-accent": "{cut.accent}",
                "data-slam": if cut.slam { "true" } else { "false" },
                "aria-hidden": "true",
            }

            // Live 60fps Canvas FX Layer
            canvas { id: "intro-fx-canvas", class: "intro-fx-canvas", "aria-hidden": "true" }

            // Slim Top Broadcast HUD
            header { class: "intro-hud-top",
                div { class: "intro-hud-brand",
                    div { class: "intro-monogram", aria_hidden: "true", IcoFlame {} }
                    div { class: "intro-brand-meta",
                        span { class: "intro-brand-tag", "KRISIS KARHUTLA // DOSSIER" }
                        span { class: "intro-brand-mini", "{active_src.badge} • {cut.start_sec:.1}s–{cut.end_sec:.1}s" }
                    }
                }

                div { class: "intro-hud-smpte",
                    div { class: "smpte-bars", aria_hidden: "true",
                        span { class: "sb-silver" }
                        span { class: "sb-yellow" }
                        span { class: "sb-cyan" }
                        span { class: "sb-green" }
                        span { class: "sb-magenta" }
                        span { class: "sb-red" }
                        span { class: "sb-blue" }
                    }
                    div { class: "intro-scrubber intro-scrubber-14", role: "tablist", aria_label: "Pilih Adegan Intro",
                        for (i, c) in CUTS.iter().enumerate() {
                            button {
                                r#type: "button",
                                key: "{c.id}",
                                role: "tab",
                                aria_selected: if i == cur_i { "true" } else { "false" },
                                aria_label: "Adegan {c.pixel_num}",
                                class: "intro-scrub-seg",
                                "data-active": if i == cur_i { "true" } else { "false" },
                                "data-passed": if i < cur_i { "true" } else { "false" },
                                onclick: move |e| {
                                    e.stop_propagation();
                                    cut_idx.set(i);
                                    beat_ticks.set(0);
                                    auto_play.set(false);
                                },
                                span { class: "sr-only", "{c.code}" }
                            }
                        }
                    }
                    div { class: "intro-beat-progress", aria_hidden: "true",
                        div {
                            class: "intro-beat-fill",
                            style: "inline-size: {beat_pct:.0}%;",
                        }
                    }
                }

                div { class: "intro-hud-actions",
                    button {
                        r#type: "button",
                        class: "intro-ghost-btn intro-audio-btn",
                        id: "btn-intro-audio",
                        "data-active": if audio_active { "true" } else { "false" },
                        "data-needs-unlock": if needs_unlock { "true" } else { "false" },
                        "{audio_lbl}"
                    }
                    button {
                        r#type: "button",
                        class: "intro-ghost-btn",
                        id: "btn-reel-toggle",
                        onclick: move |e| {
                            e.stop_propagation();
                            auto_play.set(!auto_play());
                        },
                        if is_paused { "PLAY" } else { "PAUSE" }
                    }
                    button {
                        r#type: "button",
                        class: "intro-ghost-btn",
                        id: "btn-intro-open-archive",
                        onclick: move |e| {
                            e.stop_propagation();
                            {
                                let mut w = state.write();
                                w.active_doc_clip = cut.video_slot;
                                w.docs_modal_open = true;
                            }
                            view.set(AppView::Home);
                        },
                        "ARSIP VIDEO"
                    }
                    button {
                        r#type: "button",
                        class: "intro-ghost-btn",
                        id: "btn-intro-direct-dash",
                        onclick: move |e| {
                            e.stop_propagation();
                            view.set(AppView::Dashboard);
                        },
                        "TELEMETRI"
                    }
                    button {
                        r#type: "button",
                        class: "intro-ghost-cta",
                        id: "btn-enter-dashboard",
                        onclick: move |e| {
                            e.stop_propagation();
                            view.set(AppView::Home);
                        },
                        "HUB 4-LAYAR →"
                    }
                }
            }

            // Full-viewport Interactive Problem-First Storytelling Stage
            main {
                class: "intro-cinema-stage intro-single-stage",
                onclick: move |_| {
                    let next = (cur_i + 1) % CUTS.len();
                    cut_idx.set(next);
                    beat_ticks.set(0);
                },

                div { class: "intro-reticles", "aria-hidden": "true",
                    span { class: "intro-reticle-tl" }
                    span { class: "intro-reticle-tr" }
                    span { class: "intro-reticle-bl" }
                    span { class: "intro-reticle-br" }
                }
                div { class: "intro-rec-hud", "data-accent": "{cut.accent}",
                    span { class: "intro-rec-dot", "aria-hidden": "true" }
                    span { "REC ● {cut.hud_badge}" }
                }

                div {
                    key: "{cut.id}",
                    class: "intro-single-headline intro-kick-{cut.kick}",
                    "data-accent": "{cut.accent}",
                    "data-slam": if cut.slam { "true" } else { "false" },
                    "data-finale": if cur_i + 1 == CUTS.len() { "true" } else { "false" },

                    div { class: "intro-cut-stamp", "{cut.code} // {active_src.badge}" }
                    div { class: "intro-title-stack",
                        span { class: "intro-echo-word", "aria-hidden": "true", "{cut.title}" }
                        h1 { class: "intro-montage-title crt-aberration", "{cut.title}" }
                    }
                    p { class: "intro-montage-sub", "{cut.sub_caption}" }

                    if cur_i + 1 == CUTS.len() {
                        div { class: "cut-finale-actions",
                            button {
                                r#type: "button",
                                class: "intro-ghost-cta intro-finale-cta",
                                id: "btn-intro-launch-live",
                                onclick: move |e| {
                                    e.stop_propagation();
                                    view.set(AppView::Home);
                                },
                                "BUKA HUB 4-LAYAR →"
                            }
                        }
                    }
                }

                if cut.pixel_align == "left" {
                    div { key: "num-{cut.id}", class: "cut-pixel-corner cut-pixel-left crt-aberration cut-enter", "{cut.pixel_num}" }
                } else {
                    div { key: "num-{cut.id}", class: "cut-pixel-corner cut-pixel-right crt-aberration cut-enter", "{cut.pixel_num}" }
                }

                div { class: "intro-stage-hint", "KLIK / SCROLL / ← → POTONG ADEGAN • ENTER MASUK HUB 4-LAYAR ({cur_i + 1}/14)" }
            }

            // Slim Transparent Bottom Broadcast Strip
            footer { class: "intro-hud-bottom",
                div { class: "intro-hud-left-marks",
                    span { class: "intro-tiny-mark", "FAST-CUT" }
                    span { class: "intro-tiny-mark", if is_paused { "PAUSED" } else { "LIVE-TAPE" } }
                }
                div { class: "intro-marquee-viewport",
                    div { class: "intro-marquee-track",
                        span { class: "intro-marquee-item", "{ticker_copy}" }
                        span { class: "intro-marquee-item", aria_hidden: "true", "{ticker_copy}" }
                    }
                }
                div { class: "intro-hud-tc",
                    div { class: "vu-bars", "data-live": if !is_paused { "true" } else { "false" }, aria_hidden: "true",
                        span { class: "vu-b1" }
                        span { class: "vu-b2" }
                        span { class: "vu-b3" }
                        span { class: "vu-b4" }
                        span { class: "vu-b5" }
                    }
                    span { class: "intro-tc-val crt-aberration", "{tc}" }
                }
            }
        }
    }
}
