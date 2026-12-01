# Riset produk AXION

**30 November 2026 · Ringkasan keputusan**  
[SDD](../../.specs/README.md) · [Orkestrasi dan skala](02-agent-runtime.md) · [Koneksi](03-provider-integrations.md) · [Workflow dan tools](04-workflows-tools.md)

AXION mengejar satu tempat kerja untuk mengubah tujuan menjadi hasil yang bisa dibuka, diperiksa, diperbarui dan dilanjutkan. Pembeda yang perlu dibuktikan adalah kontinuitas antara kode, riset, data, office dan publikasi. Produk dapat menunjukkan alur sumber → angka → slide → draf email beserta asal-usul dan hasil pemeriksaan dari tiap bagian.

## Pelajaran dari produk yang sudah ada

| Bukti publik | Implikasi bagi AXION |
| --- | --- |
| Codex dan VS Code menawarkan sesi paralel, worktree dan review perubahan. Ini membuktikan pola interaksi sudah digunakan. | Pertahankan review diff dan jalur ke file. Pecah pekerjaan berdasarkan batas tulis; siapkan jalur serial saat dua perubahan menyentuh area yang sama. [OpenAI](https://openai.com/index/introducing-the-codex-app/) · [VS Code](https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions) |
| QoderWake menempatkan profil Waker, kelompok, alur dan pekerjaan berulang pada lapisan yang berbeda. | Pisahkan konfigurasi agen, run, trigger, attempt dan host. Tunjukkan kapan perangkat harus menyala. Uji wake dedup, lease dan recovery sebelum menawarkan mode terjadwal. [QoderWake](https://docs.qoder.com/qoderwake/overview) |
| Gemini Deep Research menawarkan rencana dan pemilihan sumber. Microsoft menawarkan navigasi dari chat ke perubahan workbook. | Jadikan source scope dan preview tersedia saat pengguna membutuhkannya. Sediakan anchor ke klaim, halaman/range atau diff. Simpan artifact editable beserta input dan verifier. [Gemini](https://support.google.com/gemini/answer/15719111?co=GENIE.Platform%3DDesktop) · [Microsoft](https://learn.microsoft.com/en-us/microsoft-365/copilot/release-notes) |
| Proyek eksperimen OpenAI mencapai sekitar satu juta LOC dalam beberapa bulan dengan praktik engineering, agents, dokumentasi dan feedback dari tooling. | Ukur indeks besar dan hasil task secara terpisah. Gunakan repositori nyata, commit yang dipatok, tes independen dan biaya terukur untuk klaim pengguna. [OpenAI Harness Engineering](https://openai.com/index/harness-engineering/) |
| Temporal mendokumentasikan retry, history, idempotensi aktivitas. LangGraph mendeskripsikan checkpoint dan replay langkah. | Gunakan runtime Rust/redb yang ada dengan ledger durable. Catat intent dan rekonsiliasi efek; simpan checkpoint di batas yang aman. Standardisasi perilaku sebelum menambah worker. [Temporal](https://docs.temporal.io/activity-definition) · [LangGraph](https://docs.langchain.com/oss/python/langgraph/durable-execution) |
| Hak akses model, operator dan data berbeda antar vendor dan distribusi. OpenAI membedakan billing API/ChatGPT, sedangkan Google menyediakan Picker untuk folder/file pilihan pengguna. | Rute default memakai lokal atau API resmi. Kartu koneksi mengungkap penggunaan, akun dan scope. Uji tiap rute tambahan dengan aturan integrasi dan eligibility yang didukung. [OpenAI billing](https://help.openai.com/en/articles/9039756-billing-settings-in-chatgpt-vs-platform) · [Google Picker desktop](https://developers.google.com/workspace/drive/picker/guides/desktop-mobile-picker) |

Sumber publik diperiksa pada 30 November 2026. Fitur publik menunjukkan kemungkinan pendekatan dan tidak mengukur performa relatif AXION. Catatan pendalaman menyertakan batas tiap bukti.

## Urutan manfaat yang bisa diuji

1. **AI benar-benar merespons.** Gunakan jalur provider yang sudah ada dan sambungkan composer, streaming, persistence, cancel dan restart. Lakukan smoke real-provider dan tes deterministik terpisah.
2. **Pekerjaan bisa dihentikan dan diperiksa.** Tool terdaftar, sandbox, izin langsung, bukti persetujuan, intent efek dan receipt. Isolasi data antar-run serta lindungi pekerjaan pengguna.
3. **Tiga hasil nyata dalam satu UI.** Patch + tes, laporan dengan anchor sumber, dan file office/data yang dapat divalidasi. Tambah review hubungan antarhasil dan re-run bagian yang data inputnya berubah.
4. **Otomasi untuk pekerjaan yang cocok.** Uji strategi tunggal, tahap tetap dan tim dengan fixtures berpasangan. Biaya, waktu, ketepatan, retry, konflik dan recovery ikut menentukan pemilihan. Jadwal durable memakai jam yang dapat diuji dan mekanisme missed-run yang kelihatan.
5. **Perluas sesuai bukti.** Konektor, agen vendor, browser, simulator, desktop, media dan multi-repo tetap memakai batas kapabilitas. Engineer bisa memperluas lewat registry berversi, fixture dan profil yang bisa diuji secara terpisah.

## Eksperimen produk setelah implementasi

| Pertanyaan | Cara menguji |
| --- | --- |
| Bisakah pengguna perangkat baru mencapai hasil tanpa menebak status? | Uji tugas baru dari Home pada instalasi bersih. Rekam waktu ke hasil, letak kebingungan, keberhasilan cancel, prove restart dan penerimaan artifact. |
| Apakah kolaborasi agen layak untuk proyek nyata? | Jalankan skenario dari scope sederhana hingga perubahan lintas modul. Bandingkan strategi dengan model/anggaran yang sama dan tes tersembunyi. |
| Apakah bukti membuat pengguna lebih cepat memeriksa dan merevisi? | Beri klaim kontroversial dan satu angka spreadsheet yang sengaja salah pada fixture. Ukur apakah pengguna dapat menemukan sumber dan memperbarui hasil turunannya. |
| Bisakah batas aplikasi dan provider dipahami user? | Tunjukkan profil akun yang sudah habis kuota, jalur API berbayar lain, koneksi expired dan sandbox unavailable. Amati apakah pengguna dapat pulih tanpa salah billing atau grant. |
| Bisakah satu workspace menggantikan pergantian aplikasi yang berulang? | Peragakan proyek komposit. Ukur perpindahan aplikasi yang diwajibkan, kecepatan membuka revisi yang benar, dan kualitas ekspor untuk editor penerima. |

Target kuantitatif, fixture, pelepasan fitur dan keputusan threshold berada di [kontrak evaluasi](../../.specs/quality/test-strategy.md).
