# Thaaan Amp (VST3)

Plugin simulator amplifier gitar VST3 64-bit untuk Windows yang dirancang supaya sinyal gitar dari input `Line In` motherboard maupun *audio interface* dapat langsung masuk bersih ke Voicemeeter Banana, Voicemeeter Potato, atau DAW. Mesin DSP-nya ditulis dengan Rust di atas `nih-plug` berjendela tetap `940 x 560` piksel. Tanpa konfigurasi rumit.

![Tampilan Thaaan Amp VST3](docs/assets/thaaan-amp-ui.png)

## Prasyarat

- Windows 10 atau Windows 11 arsitektur 64-bit.
- Kabel gitar yang terhubung ke *audio interface* (input Hi-Z/Inst) atau input `Line In` pada kartu suara komputer.
- Host VST3 64-bit, misalnya [Thaaan Host](https://github.com/Thaaan184/Thaaan-Host/releases) untuk jalur *insert* Voicemeeter atau DAW (Reaper, FL Studio, Ableton Live, maupun Cubase).

## Langkah 1: Instalasi Thaaan Amp

Unduh paket rilis terbaru dari halaman [Releases](https://github.com/Thaaan184/VST3-Extention/releases). Anda dapat memilih pemasangan otomatis lewat installer atau pemasangan manual memakai arsip `.zip`.

### Opsi A: Menggunakan Installer `.exe` (Disarankan)

Unduh berkas `Thaaan-Amp-v1.1.1-x64-setup.exe`, lalu jalankan dengan izin administrator karena folder VST3 sistem berada di `Program Files`. Biarkan jalur mengarah ke `C:\Program Files\Common Files\VST3\ThaaanAmp.vst3` sampai selesai. Plugin ini dapat dihapus lewat *Installed apps*.

### Opsi B: Pemasangan Manual dari `.zip`

1. Unduh dan ekstrak `Thaaan-Amp-v1.1.1-win64-vst3.zip` ke folder sementara, lalu salin folder `ThaaanAmp.vst3` ke dalam `C:\Program Files\Common Files\VST3\`.
2. Pastikan struktur akhir di dalamnya adalah `C:\Program Files\Common Files\VST3\ThaaanAmp.vst3\Contents\x86_64-win\ThaaanAmp.vst3`.

## Langkah 2: Memasang di Thaaan Host (Voicemeeter Banana / Potato)

1. Buka **Thaaan Host** (jika belum terpasang, ikuti panduan di repositori [Thaaan Host](https://github.com/Thaaan184/Thaaan-Host)).
2. Klik tombol **Setup** di topbar, centang garis input gitar Anda (biasanya `3-4` untuk Strip 2), lalu klik **Auto-Integrate**. Fitur ini hanya menyalakan `Patch.Insert` tanpa mengubah EQ, Gain, Comp, Gate, maupun routing bus Voicemeeter Anda.
3. Klik **Scan** di topbar agar `Thaaan Amp` muncul pada daftar plugin.
4. Tekan **+ Plugin** pada strip gitar, pilih **Thaaan Amp**, lalu klik **UI** untuk membuka panel ampli.
5. Aktifkan tombol **MONO** pada strip gitar bila kabel gitar Anda hanya masuk lewat satu kanal (kiri atau kanan), kemudian atur *gain* strip Voicemeeter di sekitar `0,0 dB` untuk menjaga *headroom*.

## Langkah 3: Memasang di DAW (Reaper, FL Studio, Ableton, Cubase)

1. Buka pengaturan plugin di DAW Anda dan jalankan pemindaian ulang folder VST3 standar (`C:\Program Files\Common Files\VST3`).
2. Muat `Thaaan Amp` pada slot efek track audio gitar Anda.
3. Pastikan *sample rate* proyek sesuai dengan perangkat audio (umumnya `48000 Hz`) dan aktifkan *input monitoring* pada track tersebut.

## Rantai Sinyal

Seluruh tahap DSP diproses berurutan dari kiri ke kanan dengan konvolusi kabinet *zero-latency*, sehingga permainan terasa responsif saat dipakai secara langsung.

```text
Input (65 Hz HPF + Notch 50/60 Hz + Hi-Z Bright EQ + Noise Gate)
  -> Tuner Kromatik (YIN)
  -> Compressor dan Overdrive
  -> Amp Head (Clean / Crunch / Lead / Metal)
  -> Cabinet IR (3 bawaan / custom .wav)
  -> Chorus -> Delay -> Reverb
  -> Output Gain + Brickwall Limiter (-0,3 dBFS)
```

Input `Line In` standar motherboard umumnya memiliki impedansi rendah yang meredam frekuensi tinggi gitar pasif. Tahap awal plugin menyertakan *high-shelf* `3200 Hz` sebesar `+4,5 dB` (`Q = 0,7`) untuk menjaga ketajaman petikan senar, ditemani filter *high-pass* `65 Hz` dan dua *notch* sempit pada `50 Hz` serta `60 Hz` (`Q = 12,0`) guna menekan dengung listrik. Di bagian belakang, *noise gate* dengan histeresis `4 dB` menahan derau tanpa memotong ujung nada secara kasar, sementara *brickwall limiter* di `-0,3 dBFS` mencegah puncak sinyal pecah saat genjrengan keras.

## Preset Bawaan

Tersedia lima preset siap pakai dan total 31 parameter yang dapat diotomatisasi dari host atau DAW.

| Preset | Amp Head | Kabinet | Comp | OD | Modul FX Aktif |
|---|---|---|---|---|---|
| `Clean Jernih` | `Clean` | `1x12 Open Clean` | ON | OFF | Reverb (`16%`) |
| `Indo Pop Warm` | `Clean` | `1x12 Open Clean` | ON | OFF | Chorus (`24%`), Delay (`280 ms`, `14%`), Reverb (`20%`) |
| `Blues Crunch` | `Crunch` | `4x12 Vintage British` | OFF | ON (`38%`) | Reverb (`15%`) |
| `Rock Drive` | `Crunch` | `4x12 Modern Tight` | OFF | ON (`55%`) | Reverb (`10%`) |
| `Lead Solo` | `Lead` | `4x12 Modern Tight` | ON | ON (`48%`) | Delay (`380 ms`, `24%`), Reverb (`22%`) |

Selain tiga simulasi kabinet bawaan (`1x12 Open Clean`, `4x12 Vintage British`, dan `4x12 Modern Tight`), panel **CABINET IR** menerima berkas *impulse response* `.wav` kustom pilihan Anda.

## Kontrol Antarmuka

Seret knob ke atas atau ke bawah memakai mouse untuk mengubah nilai parameter, tahan tombol `Shift` saat menyeret untuk pengaturan yang lebih halus, lalu klik dua kali bila Anda ingin mengembalikan knob ke posisi awal.

## Build dari Sumber

Pasang Rust toolchain target `x86_64-pc-windows-msvc`, kemudian jalankan perintah berikut dari root repositori:

```powershell
cargo test --workspace
cargo xtask bundle thaaan-amp --release
```

Paket VST3 keluaran akan berada di `target\bundled\ThaaanAmp.vst3`. Pengujian otomatis mencakup 15 pengujian unit pada `thaaan-dsp` dan satu pengujian integrasi penuh pada `thaaan-amp`. Untuk mengemas installer Windows secara lokal dengan NSIS, jalankan `makensis.exe installer\thaaan-amp.nsi` setelah folder `release` dibuat.
