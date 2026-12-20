# Design System: Industrial Hardware Rack

Dokumen ini menjadi acuan visual tunggal untuk `Thaaan Amp` (`VST3-Extention`) dan `Thaaan Host`.

- **Mode:** Operate (alat audio harian untuk mengatur suara gitar dan rantai plugin dengan cepat)
- **Dials:** `ENERGY 1` / `RHYTHM 1` / `MOTION 1`

## Palet Warna

Tiga warna netral inti dan satu aksen aktif, ditambah warna semantik khusus meter sinyal audio.

| Token | Hex | Peran | Alasan |
|---|---|---|---|
| `bg-canvas` | `#141517` | Background utama jendela | Mengurangi silau saat dipakai malam di samping Voicemeeter Banana |
| `bg-surface` | `#1D1F23` | Panel blok modul (Input, Stomp, Amp, Cab, FX) | Memisahkan fungsi rantai sinyal tanpa garis dekoratif berlapis |
| `bg-recessed` | `#101113` | Layar tuner, latar meter, dan slot nilai | Memberi kedalaman taktil layaknya layar LED terbenam di rak hardware |
| `border-subtle` | `#2C3037` | Garis tepi panel dan pemisah seksi | Batas 1 px yang tegas tanpa bayangan besar yang mengaburkan hirarki |
| `text-primary` | `#EAECEF` | Judul modul, nilai aktif, nama preset | Kontras lebih dari 13:1 terhadap `#141517` |
| `text-secondary` | `#9AA1AC` | Label parameter (`GAIN`, `BASS`, `MIX`) | Kontras lebih dari 5.5:1 (lulus WCAG AA) tanpa menyaingi nilai utama |
| `text-muted` | `#6C737F` | Status nonaktif / bypass | Menunjukkan blok yang dilewati tanpa membingungkan status aktif |
| `accent-amber` | `#E59538` | Arc knob aktif, LED ON, tombol preset aktif | Menjaga fokus mata pada parameter aktif dan status daya |
| `signal-ok` | `#2FB36D` | Meter level sehat (`< -6 dB`) dan indikator nada tepat | Konvensi universal meter audio dan tuner kromatik |
| `signal-warn` | `#E59538` | Meter level tinggi (`-6 dB` sampai `0 dB`) | Peringatan headroom konsisten dengan warna aksen |
| `signal-clip` | `#E5484D` | Meter puncak (`>= 0 dB`) | Penanda clipping instan agar gitar tidak pecah |

## Tipografi

- **Font UI:** Sans-serif teknis bersih (`Segoe UI` bawaan sistem / font proporsional egui) untuk semua label, tombol, dan judul modul.
- **Angka:** `tabular-nums` / font monospace pada bacaan `Hz`, `dB`, `ms`, `%`, dan cents tuner agar angka tidak melompat saat knob digeser.
- **Skala tetap:** Header wordmark `15 px`, judul modul `11 px` (semibold, tracking tipis), label knob `10 px`, bacaan nilai `11 px`, nada tuner `18 px`.

## Tata Letak & Kontrol

- **Ukuran jendela `Thaaan Amp`:** `940 x 560` logis tetap agar seluruh rantai (`Input/Hi-Z` -> `Comp` -> `Overdrive` -> `Amp Head` -> `Cab IR` -> `Chorus` -> `Delay` -> `Reverb` -> `Output`) terlihat sekaligus dalam satu layar tanpa scroll.
- **Radius:** Panel rak `6 px`, tombol kontrol `4 px`, dial knob bulat penuh. Tidak memakai bentuk kapsul di semua elemen.
- **Interaksi knob:** Drag vertikal untuk ubah nilai (`Shift` untuk fine control), double-click untuk reset ke default, hover menyorot ring dial.
- **State lengkap:** Setiap blok memiliki state aktif, bypass (dimmed), dan hover/focus yang jelas. Loader Cab IR menampilkan status kosong, nama berkas termuat, atau pesan error bila berkas WAV tidak valid.
- **Gerak (`MOTION 1`):** Hanya perubahan state fungsional (`150 ms` untuk hover/toggle) serta update meter dan tuner real-time. Tidak ada animasi dekoratif.
