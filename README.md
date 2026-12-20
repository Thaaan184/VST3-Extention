# Thaaan Amp (VST3)

Plugin simulator amplifier gitar dalam format VST3 (Windows 64-bit) yang dibuat agar gitar dari input `Line In` motherboard dapat langsung masuk bersih ke Voicemeeter Banana atau DAW Anda tanpa pengaturan rumit. Kode DSP-nya ditulis dengan Rust dari pengembangan `crates/ampli-dsp` milik `AmpliTerminal`. Paket ini memakai `nih-plug` dan antarmuka Industrial Hardware Rack berukuran tetap `940 x 560` piksel.

![Tampilan Thaaan Amp VST3](docs/assets/thaaan-amp-ui.png)

## Rantai Sinyal

Seluruh pemrosesan berjalan dari kiri ke kanan tanpa jeda sampel tambahan (*zero-latency*) pada konvolusi kabinet, sehingga permainan gitar langsung terasa responsif saat dipakai secara real-time pada jalur *insert* Voicemeeter Banana.

```text
Input Line-In (65 Hz HPF + Notch 50/60 Hz + Hi-Z Bright EQ + Noise Gate)
  -> Tuner Kromatik (YIN)
  -> Compressor & Overdrive
  -> Amp Head (Clean / Crunch / Lead / Metal)
  -> Cabinet IR (3 bawaan / custom .wav)
  -> Chorus -> Delay -> Reverb
  -> Output Gain + Brickwall Limiter (-0,3 dBFS)
```

Input motherboard seperti Realtek ALC897 umumnya memiliki impedansi rendah, sehingga nada tinggi gitar pasif mudah teredam ketika disambungkan langsung tanpa *audio interface*. Tahap awal plugin itu memakai *high-shelf* `3200 Hz` sebesar `+4,5 dB` (`Q = 0,7`) untuk mengembalikan ketajaman suara. Selain itu, ada filter *high-pass* `65 Hz` dan *notch* sempit pada `50 Hz` serta `60 Hz` (`Q = 12,0`) untuk menekan dengung listrik. *Noise gate* bawaannya juga memakai histeresis `4 dB` supaya ujung nada senar tidak terputus mendadak.

Bagian keluaran memasang *brickwall limiter* di ambang `-0,3 dBFS` (`0,96605087`). Batas itu akan menahan puncak sinyal agar tidak melampaui nol digital saat Anda menggenjreng keras ke Discord atau rekaman.

## Daftar Preset Bawaan

Ada lima preset siap pakai dan total 31 parameter VST3 yang dapat dikendalikan dari host Anda.

| Preset | Channel Amp | Kabinet | Comp | OD | Modul FX Aktif |
|---|---|---|---|---|---|
| `Clean Jernih` | `Clean` | `1x12 Open Clean` | ON | OFF | Reverb (`16%`) |
| `Indo Pop Warm` | `Clean` | `1x12 Open Clean` | ON | OFF | Chorus (`24%`), Delay (`280 ms`, `14%`), Reverb (`20%`) |
| `Blues Crunch` | `Crunch` | `4x12 Vintage British` | OFF | ON (`38%`) | Reverb (`15%`) |
| `Rock Drive` | `Crunch` | `4x12 Modern Tight` | OFF | ON (`55%`) | Reverb (`10%`) |
| `Lead Solo` | `Lead` | `4x12 Modern Tight` | ON | ON (`48%`) | Delay (`380 ms`, `24%`), Reverb (`22%`) |

Selain tiga kabinet bawaan (`1x12 Open Clean`, `4x12 Vintage British`, dan `4x12 Modern Tight`), Anda dapat memuat berkas *impulse response* `.wav` sendiri melalui tombol loader pada panel `CABINET IR`.

## Pemasangan di Windows

1. Unduh berkas `Thaaan-Amp-v1.0.0-win64-vst3.zip` (`~2,1 MB` arsip rilis) lalu ekstrak isinya ke folder sementara.
2. Salin folder `ThaaanAmp.vst3` tersebut ke direktori `C:\Program Files\Common Files\VST3\`.
3. Pindai ulang daftar plugin pada Thaaan Host atau DAW seperti FL Studio dan Reaper, lalu pilih `Thaaan Amp`.

Untuk pemakaian bersama Voicemeeter Banana, aktifkan `Patch Insert` pada kanal input gitar Anda, misalnya Strip 2 kanal `3-4`, kemudian muat `Thaaan Amp` melalui Thaaan Host agar jalur `Mic Utama` tetap berjalan terpisah. Aktifkan juga tombol `Mono` dan atur `Gain` di `0,0 dB` supaya *headroom* setiap preset tetap terjaga.

## Kontrol Antarmuka

Knob pada jendela plugin itu dapat digeser ke atas atau ke bawah memakai mouse. Jika Anda menahan tombol `Shift` saat menyeret, penyesuaian akan berubah menjadi lebih halus. Klik dua kali akan mengembalikan nilai parameter ke posisi bawaan.

## Membangun dari Sumber

Pastikan Rust toolchain dengan target `x86_64-pc-windows-msvc` sudah terpasang, kemudian jalankan perintah berikut dari root repositori:

```powershell
cargo test --workspace
cargo xtask bundle thaaan-amp --release
```

Hasil paket plugin itu akan tersimpan di `target\bundled\ThaaanAmp.vst3`. Pengujian otomatis yang ikut disertakan mencakup 15 test pada crate `thaaan-dsp` dan satu pengujian rig penuh pada `thaaan-amp`.
