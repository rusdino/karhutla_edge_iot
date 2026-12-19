# Karhutla Edge-IoT

Sistem pemantauan dini dan kendali mitigasi asap kebakaran hutan/lahan (karhutla) berbasis **ESP32 (`no_std` Rust + Embassy)** dan **aplikasi lintas platform Rust + Dioxus 0.7** (Web, Desktop Linux/Windows, dan Android APK).

- **Web Live (GitHub Pages):** https://rusdino.github.io/karhutla_edge_iot/
- **Unduh Rilis Siap Pakai (`v0.2.0` — Android APK `arm64-v8a`, Linux, Windows, Server & Web):** https://github.com/rusdino/karhutla_edge_iot/releases/tag/v0.2.0

---

## Gambaran Singkat Cara Kerja

Seluruh komponen — firmware di ESP32 maupun simulator di laptop — memakai pustaka algoritma yang sama persis (`karhutla-core`), yaitu:
`Median-3` → kalibrasi baseline adaptif `V0` → `Kalman Filter 2-state` (`pm` & laju naik `dC/dt`) → `Fusion Index (FI)` → mesin status 4 kondisi (`NORMAL`, `WASPADA`, `BAHAYA`, `FAILSAFE`) → kendali PWM kipas 25 kHz + prakiraan AI 60 detik ke depan.

```mermaid
flowchart LR
  S["Sensor Sharp + MQ-135 / Simulasi Ruang Asap"] --> E["ESP32 / Simulator (karhutla-core)"]
  E -->|"MQTT :6669"| M["Broker Mosquitto (:6669)"]
  M --> H["Server / Desktop Host (:8080): SITL/HILS, Log CSV & Flash Sync"]
  H -->|"HTTP / WebSocket"| UI["Web WASM / Desktop / Android APK"]
  M -.->|"Direct MQTT :6669 (tanpa perantara laptop)"| MOB["Aplikasi Desktop / Android APK"]
```

---

## Mau Pakai yang Mana? (Panduan Cepat)

### 1. Coba Simulasi Tanpa Alat (Di Laptop atau Browser)
1. Unduh dari halaman [Rilis v0.2.0](https://github.com/rusdino/karhutla_edge_iot/releases/tag/v0.2.0):
   - **Linux Desktop:** **`karhutla-desktop-linux-x86_64-v0.2.0.tar.gz`** — ekstrak lalu jalankan `./karhutla-ui` (server `:8080` & broker lokal `:6669` otomatis siap).
   - **Windows Desktop:** **`karhutla-desktop-windows-x86_64-v0.2.0.zip`** — ekstrak lalu jalankan `karhutla-ui.exe`.
   - **Linux Server (*headless*):** **`karhutla-server-linux-x86_64-v0.2.0.tar.gz`** — ekstrak lalu jalankan `./karhutla-server --web-dir ./web`.
2. Atau buka https://rusdino.github.io/karhutla_edge_iot/ di browser, ketuk tombol **`Server LAN`** di bilah atas, lalu arahkan ke alamat server lokal Anda (`http://127.0.0.1:8080` atau `http://<IP_LAN>:8080`).
3. Di dashboard, pilih skenario (`Api Cepat`, `Membara Lambat`, `Udara Bersih`, atau `Putus Sensor`) lalu klik **Mulai** (`1x`–`20x`).

### 2. Pantau & Kendalikan dari HP Android
1. Unduh dan pasang **[`karhutla-android-arm64-v8a-v0.2.0.apk`](https://github.com/rusdino/karhutla_edge_iot/releases/download/v0.2.0/karhutla-android-arm64-v8a-v0.2.0.apk)** *(dibangun untuk HP Android ARM64, mendukung halaman memori 16 KB pada Android 15/16)*.
   - Jika muncul peringatan Play Protect saat instalasi *sideload*, ketuk **Detail selengkapnya → Tetap instal**.
2. Setelah aplikasi terbuka, ketuk tombol **`LAN`** di pojok kanan atas untuk memilih cara terhubung:
   - **`Server LAN (:8080)`** — hubungkan ke laptop yang menjalankan Desktop App / `karhutla-server` di Wi-Fi atau hotspot yang sama. Bisa menjalankan simulasi SITL/HILS, unduh log flash ESP32, dan melihat grafik lengkap.
   - **`Direct MQTT (:6669)`** — hubungkan langsung ke broker Mosquitto di lapangan (`tcp://<IP_BROKER>:6669`) **tanpa perlu perantara laptop** untuk memantau node ESP32 asli dan mengirim perintah cepat (`AUTO`, `MAX 100%`, `OFF 0%`, `Reset`).
   - *(Alternatif tanpa instal APK: cukup buka `http://<IP_LAN_LAPTOP>:8080` dari Chrome/Safari HP.)*

### 3. Uji dengan ESP32 Asli (`HILS` & `Riil`)
- **Mode `HILS` (ESP32 asli + asap virtual dari laptop):** laptop mengirim tegangan sensor virtual langkah per langkah (*lock-step*) ke ESP32 via MQTT, lalu ESP32 membalas hasil `FI` dan memutar kipas/LED/buzzer aslinya. Pastikan tidak menjalankan `hils.py` di terminal saat HILS sedang dijalankan lewat dashboard UI.
- **Mode `Riil` (alat lapangan nyata):** ESP32 membaca sensor fisik Sharp GP2Y1010AU0F + MQ-135 secara real-time, menyimpan cadangan ke memori flash bila Wi-Fi terputus (kapasitas 43.008 sampel), dan mencatat waktu dari modul RTC DS3231/DS1307.

---

## Wiring Diagram & Rangkaian ESP32

![Wiring Diagram ESP32 Karhutla](docs/wiring_diagram.svg)

### Tabel Pin ESP32

| Komponen | Pin Modul | Pin ESP32 | Catatan Penting |
|---|---|---|---|
| **Sharp GP2Y1010AU0F (Debu)** | `Vo` (Analog) | **`GPIO34`** (`ADC1_CH6`) | **Wajib** pembagi tegangan `10 kΩ / 20 kΩ` (`V_adc = Vo × 2/3`) |
| **Sharp GP2Y1010AU0F** | `LED` (Trigger) | **`GPIO4`** | Aktif `LOW`; `V-LED` pasang `R 150 Ω` ke `5V` + `C 220 µF` ke `GND` |
| **MQ-135 (Gas)** | `AO` (Analog) | **`GPIO35`** (`ADC1_CH7`) | **Wajib** pembagi tegangan `10 kΩ / 20 kΩ` (`V_adc = AO × 2/3`) |
| **RTC DS3231 / DS1307** | `SDA` / `SCL` | **`GPIO21`** / **`GPIO22`** | Bus I2C `0x68` (`100 kHz`), catu `3.3V`, baterai `CR2032` |
| **Driver MOSFET + Kipas DC** | `Gate` | **`GPIO18`** (`PWM 25 kHz`) | Resistor seri `100 Ω` + *pull-down* `10 kΩ` ke `GND`; dioda flyback paralel kipas |
| **Buzzer Pasif / Piezo** | `+` / `Signal` | **`GPIO23`** (`LEDC PWM`) | `Timer1 / Channel1`, 8-bit, *duty* `50%`, default **`3 kHz`** (dapat dituning **`500–6000 Hz`** & disimpan di Flash). Piezo kapasitif: seri `R 470 Ω–1 kΩ`. Buzzer pasif elektromagnetik / arus besar: **pakai driver MOSFET / NPN** + dioda *flyback* dari `5V` |
| **LED Status FSM** | `Anoda` | **`GPIO25` / `26` / `27`** | Hijau (`25`), Kuning (`26`), Merah (`27`), masing-masing seri `R 220 Ω` ke `GND` |

> [!CAUTION]
> **Aturan Keselamatan Hardware:**
> 1. Tegangan maksimum pin ADC ESP32 adalah **3,3 V**, sedangkan `Vo` Sharp (~3,6–4,5 V) dan `AO` MQ-135 (hingga 5 V) lebih tinggi. Pembagi tegangan `10 kΩ / 20 kΩ` wajib dipasang agar ESP32 tidak rusak.
> 2. Gunakan **`GPIO34` & `GPIO35` (`ADC1`)** — jangan dipindah ke pin `ADC2` karena `ADC2` tidak dapat dibaca saat Wi-Fi ESP32 aktif.
> 3. **Driver `GPIO23` (Buzzer Pasif / Piezo):** jangan menggerakkan buzzer elektromagnetik (`~16–50 Ω`) langsung dari `GPIO23` karena arus lonjakan (*~80–200 mA*) dapat menjatuhkan rel `3,3 V`, mengacaukan pembacaan `ADC1`, dan merusak pin. Gunakan **MOSFET (*logic-level*) / transistor NPN** (resistor seri *gate/base* + *pull-down* `10 kΩ` + dioda *flyback* paralel beban induktif) dari rel `5V`; untuk cakram piezo kapasitif murni, pasang resistor seri `470 Ω–1 kΩ`.
> 4. Satukan seluruh jalur **`GND`** (ESP32, catu daya `5V`/`12V` kipas, sensor, RTC, dan Source MOSFET/driver buzzer).

### Kalibrasi Sensor Sebelum Dipakai di Lapangan
1. **Sharp GP2Y1010AU0F:** ukur tegangan bersih (`DUST_V0`) di udara bersih dan sesuaikan faktor `DUST_SLOPE` terhadap alat ukur PM referensi.
2. **MQ-135:** panaskan (*preheat*) sensor selama **24–48 jam**, ukur resistansi di udara bersih, lalu isi `MQ_RS_CLEAN_KOHM` serta pastikan nilai `MQ_RL_KOHM` cocok dengan modul fisik Anda.
3. Parameter kalibrasi tersimpan di [lib.rs](firmware/karhutla_esp32_rs/crates/karhutla-core/src/lib.rs) (dan `config.py` / [config.h](firmware/karhutla_esp32/include/config.h) jika memakai fallback).

<details>
<summary><strong>Lihat Tabel 8 Pola Bunyi Buzzer Komposit (<code>GPIO23</code>)</strong></summary>

Pada firmware Rust Embassy, buzzer membedakan kondisi bahaya (`AlarmState`) sekaligus kondisi memori backup flash penuh (`43.008` sampel):

| Status FSM | Memori Flash Normal | Memori Flash Penuh (`storage_full = true`) |
|---|---|---|
| **`NORMAL`** | Mati (`0 ms`) | `1500 ms ON`, `1500 ms OFF` (siklus `3000 ms`) |
| **`WASPADA`** | `100 ms ON`, `1900 ms OFF` (siklus `2000 ms`) | `1500 ms ON`, `250 ms OFF`, `100 ms ON`, `1150 ms OFF` (siklus `3000 ms`) |
| **`BAHAYA`** | `200 ms ON`, `200 ms OFF` (siklus `400 ms`) | `1500 ms ON`, `200 ms OFF`, `4×(150 ms ON, 150 ms OFF)`, `300 ms OFF` (siklus `3200 ms`) |
| **`FAILSAFE`** | `100 ms ON`, `100 ms OFF`, `100 ms ON`, `1700 ms OFF` (siklus `2000 ms`) | `1500 ms ON`, `250 ms OFF`, `100 ms ON`, `100 ms OFF`, `100 ms ON`, `950 ms OFF` (siklus `3000 ms`) |

</details>

---

## Menjalankan & Build dari Source Code

### 1. Aplikasi Host, Web & Desktop (`karhutla_app/`)
Pastikan Rust dan `dioxus-cli@0.7.10` sudah terpasang (serta `mosquitto` jika ingin menguji broker/HILS):
```bash
# Jalankan semua pengujian Rust (termasuk uji live Direct MQTT dengan Mosquitto)
cd karhutla_app && cargo test --workspace

# Build Web WASM lalu jalankan server + UI di http://localhost:8080
cd apps/karhutla-ui && dx build --platform web
cd ../.. && cargo run -p karhutla-server -- --web-dir target/dx/karhutla-ui/debug/web/public

# Atau jalankan aplikasi Desktop (Embedded Host :8080 + MQTT :6669)
cd apps/karhutla-ui && dx serve --platform desktop
```

Untuk membangun Android APK secara lokal (jika `ANDROID_HOME` & `ANDROID_NDK_HOME` sudah terpasang):
```bash
./karhutla_app/scripts/build_android_apk.sh
```
*(Build otomatis untuk Web, Desktop Linux, dan Android APK `arm64-v8a` juga tersedia di [build-apps.yml](.github/workflows/build-apps.yml).)*

### 2. Firmware ESP32 Utama: Rust `no_std` + Embassy (`firmware/karhutla_esp32_rs/`)
Pengaturan Wi-Fi default di `mod cfg` pada [lib.rs](firmware/karhutla_esp32_rs/crates/karhutla-core/src/lib.rs) menggunakan jaringan primer **`TestingEsp3201`** dan cadangan (*fallback*) **`Hotspot LSKK`**, serta dapat ditimpa saat kompilasi lewat variabel lingkungan `KARHUTLA_WIFI_SSID`, `KARHUTLA_WIFI_PASS`, `KARHUTLA_WIFI_FALLBACK_SSID`, `KARHUTLA_WIFI_FALLBACK_PASS`, dan `KARHUTLA_MQTT_HOST` (default `10.8.43.15`). Edit nilai tersebut jika diperlukan, lalu flash:
```bash
export PATH="$HOME/.cargo/bin:$PATH"
source "$HOME/export-esp.sh"

# Uji logika DSP, FSM, RTC, failover Wi-Fi, dan backup flash di Linux
(cd firmware/karhutla_esp32_rs/crates/karhutla-core && cargo test --target x86_64-unknown-linux-gnu)

# (Opsional) Jalankan seluruh lapis verifikasi: no_std, unit/proptest, Kani, dan Verus
./firmware/karhutla_esp32_rs/verify_all.sh

# Build firmware (pilih mode hils atau riil)
(cd firmware/karhutla_esp32_rs/firmware && cargo +esp build --release --features hils)
(cd firmware/karhutla_esp32_rs/firmware && cargo +esp build --release --no-default-features --features riil)

# (Opsional saat migrasi pertama) Bersihkan partisi flash logs lama ke 0xFF
espflash erase-region --port /dev/ttyUSB0 0x150000 0x2a0000

# Flash ke ESP32 dengan tabel partisi kustom (4 MiB: factory 1,25 MiB + logs 2,625 MiB)
espflash flash --port /dev/ttyUSB0 \
  --partition-table firmware/karhutla_esp32_rs/partitions.csv \
  firmware/karhutla_esp32_rs/target/xtensa-esp32-none-elf/release/karhutla-esp32
```

---

## Referensi Tambahan (Opsional)

<details>
<summary><strong>Struktur Direktori Proyek</strong></summary>

```text
karhutla_app/                    Platform terpadu Full-Rust (Dioxus 0.7 + Axum + Simulator)
  crates/karhutla-protocol/      Skema JSON, topik MQTT, konfigurasi IoT MQTT Panel
  crates/karhutla-sim/           Model ruang asap, AI tren linear, logger harian CSV/MQTT
  crates/karhutla-server/        Server Axum HTTP/WebSocket (:8080) + bridge MQTT (:6669) + HILS
  apps/karhutla-ui/              Satu kode UI untuk Web WASM, Desktop Linux, dan Android APK
  scripts/build_android_apk.sh   Skrip build & verifikasi Android APK (arm64-v8a)
firmware/karhutla_esp32_rs/      Firmware utama ESP32 (Rust no_std + Embassy)
  partitions.csv                 Tabel partisi flash 4 MiB (nvs, factory, logs 2,625 MiB)
  verify_all.sh                  Skrip verifikasi: no_std, unit/proptest, Kani, dan Verus
  verus/karhutla_proofs.rs       Bukti formal SMT Verus (unbounded)
  crates/karhutla-core/          DSP, Kalman, FSM, RTC BCD, 8 pola buzzer, codec MQTT, failover Wi-Fi, record 64B
  firmware/                      Task async kontrol 1 Hz, buzzer 20 ms, Wi-Fi/MQTT & flash log
firmware/karhutla_esp32/         Firmware fallback Native ESP-IDF (PlatformIO tanpa Arduino)
docs/wiring_diagram.svg          Diagram skematik wiring hardware ESP32
mosquitto.conf                   Konfigurasi broker Mosquitto lokal (port 6669)
config.py / core.py / plant.py / forecast.py / logger.py / dashboard.py / sitl.py / hils.py / field_node.py
                                 Skrip referensi Python
```

</details>

<details>
<summary><strong>Detail Arsitektur Firmware (Rust Embassy & Fallback ESP-IDF)</strong></summary>

- **Rust `no_std` + Embassy (`firmware/karhutla_esp32_rs/`):**
  - `control_task`: menjalankan rantai `Median3 → PM-proxy → Kalman2 → skor gas → FI → FSM → PWM LEDC 25 kHz` pada 1 Hz (mode `riil`) atau *lock-step* (mode `hils`, watchdog 5 detik). Saat MQTT putus, sampel otomatis dikirim ke antrean backup flash.
  - `buzzer_task`: berjalan independen setiap 20 ms mengevaluasi `karhutla_core::buzzer::buzzer_on` dan menggerakkan PWM LEDC `Timer1 / Channel1` (`GPIO23`, `500–6000 Hz`, default `3000 Hz`, *duty* `50%`). Frekuensi dapat dituning *live* dan diuji (`TEST_BUZZER` 2,5 detik) dari aplikasi, lalu disimpan permanen bersama parameter Kalman pada sektor Flash `0x3F_0000` (`KCFG` v2, kompatibel dengan catatan v1 lama).
  - `storage_rtc_task`: mengelola partisi flash `logs` (`0x150000`, `2,625 MiB`, kapasitas `43.008` sampel *append-only*), membaca/sinkronisasi RTC I2C (`GPIO21`/`22`, `0x68`), dan melayani sinkronisasi log CRC32 serta penghapusan dua fase (`META`, `GET`, `CLEAR`).
  - `wifi_task`, `net_task`, `mqtt_task`: mengelola Wi-Fi dengan failover otomatis (`TestingEsp3201` sebagai primer → `Hotspot LSKK` sebagai cadangan, jeda ulang 3 detik, dan kembali memprioritaskan SSID primer setelah koneksi terputus), TCP/IP `embassy-net`, *Last Will* (`karhutla/status`), heartbeat 1 Hz (`karhutla/hb`), dan topik `karhutla/log/*`. Kontrol lokal dan penyimpanan flash tetap berjalan meskipun Wi-Fi/MQTT putus.
- **Fallback Native ESP-IDF (`firmware/karhutla_esp32/`):** memakai FreeRTOS + `framework = espidf` tanpa Arduino (`controlTask` & `buzzerTask` di Core 1, Wi-Fi/`esp_mqtt_client` di Core 0). Edit [config.h](firmware/karhutla_esp32/include/config.h) lalu jalankan `pio run -e hils -t upload` atau `pio run -e riil -t upload`.

</details>

<details>
<summary><strong>Panduan Alternatif: Aplikasi Android IoT MQTT Panel & Daftar Topik MQTT</strong></summary>

Jika ingin memakai aplikasi pihak ketiga **IoT MQTT Panel** di Android:
1. Unduh/impor berkas konfigurasi siap pakai [karhutla_iot_mqtt_panel.json](karhutla_iot_mqtt_panel.json) (atau unduh langsung dari menu dashboard dengan IP LAN terbaru).
2. Pastikan firewall membuka port `6669/tcp` dan arahkan host broker ke IP LAN laptop (`mosquitto -c mosquitto.conf -v`).

| Keperluan | Topik MQTT | Format / Contoh Nilai |
|---|---|---|
| Telemetri JSON penuh | `karhutla/telemetry` | JSON (`seq`, `pm`, `gas_ppm`, `fi`, `state`, `mode`, `duty`, ...) |
| Nilai skalar dashboard HP | `karhutla/t/{pm,pm_raw,fi,dcdt,gas_ppm,g,duty,state,mode}` | Teks/angka skalar |
| Prakiraan AI (60 detik) | `karhutla/forecast` / `karhutla/f/{pm_forecast,eta_bahaya_s,slope,mae}` | JSON / angka skalar |
| Heartbeat & flash backup | `karhutla/hb` | JSON (`mode`, `rtc_ok`, `epoch_s`, `log_count`, `log_cap`, `log_full`) |
| Status koneksi node | `karhutla/status` | `online` / `offline` (*retained Last Will*) |
| Perintah override kipas | `karhutla/cmd` *(Publish)* | `AUTO`, `FORCE_MAX`, `FORCE_OFF`, atau `RESET` |
| Tuning Kalman, fusi & buzzer | `karhutla/cfg/set` / `karhutla/cfg/state` | `UNLOCK`, `TUNE:q,r,lead,w[,hz]`, `COMMIT:q,r,lead,w[,hz]`, `REVERT`, `RESET`, `TEST_BUZZER`, `TEST_BUZZER_OFF` (state JSON retained) |

</details>

<details>
<summary><strong>Skrip Referensi Python (<code>sitl.py</code>, <code>hils.py</code>, <code>dashboard.py</code>) & Auto-Logging</strong></summary>

Setelah `pip install -r requirements.txt`, skrip referensi Python juga masih tersedia:
```bash
python sitl.py --scenario all                         # uji semua skenario SITL & laporan lulus/gagal
python sitl.py --scenario flaming --ai-preempt --plot # hasilkan grafik 3-panel PNG
python hils.py --scenario flaming --speed 5 --shadow  # HILS lock-step + pembanding paritas
python field_node.py --host <IP_laptop>               # pencatat mode Riil + AI forecast
python dashboard.py                                   # dashboard web Python di :8080
```
- Seluruh sesi di server Rust maupun skrip Python otomatis dicatat harian ke `logs/karhutla_<sumber>_YYYY-MM-DD.csv` dan `logs/mqtt_YYYY-MM-DD.log`.
- Penghapusan memori flash ESP32 dilindungi mekanisme aman 2 langkah (*Sync CSV → Verifikasi CRC32 → Clear*), dan menolak menghapus (`HTTP 409 Conflict`) bila log belum terunduh.

</details>

---

## Hal Penting yang Perlu Diketahui

- **PM-proxy, bukan PM2,5 tersertifikasi:** nilai konsentrasi debu dari Sharp GP2Y1010AU0F adalah pendekatan (*PM-proxy*) dan harus dilaporkan sebagai keterbatasan sensor bila dipakai untuk evaluasi ilmiah.
- **Alarm bisa menyala lebih awal:** wajar bila sistem masuk `WASPADA` atau `BAHAYA` sebelum PM menembus `55` µg/m³, karena indeks `FI` memperhitungkan laju kenaikan (`dC/dt`) dan kontribusi gas MQ-135.
- **Keselamatan `FAILSAFE`:** jika kabel sensor debu putus/tegangan di luar rentang ≥ 5 detik (atau koneksi HILS berhenti > 5 detik), kipas otomatis dipaksa ke **70%**, kecuali operator secara sadar mengirim perintah **`FORCE_OFF`**.
