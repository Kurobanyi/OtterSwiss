<div align="center">
  <img src="assets/brand/logo.gif" alt="OtterSwiss" width="228" height="128" />
  <h1>OtterSwiss v8.2.0</h1>
  <p><strong>Suíte portátil de otimização, diagnóstico, reparo, utilitários nativos, visualizador 3D e reprodutores multimídia (vídeo por GPU e música retrô) para Windows 10 / 11 (x64)</strong></p>

  <p>
    <img src="https://img.shields.io/badge/Version-8.2.0-informational" alt="Version 8.2.0" />
    <img src="https://img.shields.io/badge/Rust-1.93%2B-orange?logo=rust" alt="Rust Version" />
    <img src="https://img.shields.io/badge/GUI-Dioxus%200.7-blue" alt="Dioxus 0.7" />
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011%20(x64)-0078D6?logo=windows" alt="Platform Windows" />
    <img src="https://img.shields.io/badge/Architecture-Native%20Win32%20RAII-success" alt="Win32 Architecture" />
    <img src="https://img.shields.io/badge/License-MIT-green" alt="MIT License" />
  </p>

  <p>🌐 <strong>Idioma:</strong> <a href="README.md">Español</a> | <a href="README.en.md">English</a> | Português | <a href="README.fr.md">Français</a> | <a href="README.de.md">Deutsch</a> | <a href="README.it.md">Italiano</a> | <a href="README.ja.md">日本語</a> | <a href="README.zh.md">中文</a></p>
</div>

---

## ⚡ O que é o OtterSwiss?

**OtterSwiss** é uma suíte de manutenção, diagnóstico e multimídia para Windows escrita inteiramente em **Rust** (Edição 2024) com interface frameless moderna em **Dioxus 0.7**.

Diferente de ferramentas baseadas em scripts opacos de PowerShell ou ajustes «placebo», o OtterSwiss opera por meio de **chamadas nativas à API Win32**, transações atômicas com **Rollback** obrigatório e arquiteturas seguras contra condições de corrida (anti-TOCTOU).

É distribuído em **duas edições compiladas separadamente**: **GitHub** (instalador clássico com atualizador automático verificado) e **Microsoft Store** (`--features ms-store`, sem atualizador próprio para delegar as atualizações ao canal oficial da Store). Cada release no GitHub publica 3 arquivos:
- `OtterSwiss-Setup-vX.Y.Z.exe`: instalador padrão do Windows com atualizador automático do GitHub.
- `OtterSwiss-Store-Setup-vX.Y.Z.exe`: instalador silencioso compilado com `--features ms-store` (sem atualizador, para gerar o pacote MSIX).
- `OtterSwiss-Store-vX.Y.Z-x64.zip`: arquivo portátil da edição Store (`exe` + `libmpv-2.dll` + avisos legais) para empacotamento MSIX ou inspeção sem executar o instalador.

O projeto é distribuído como **três executáveis** independentes:

| Executável | Função |
|---|---|
| `otter_swiss.exe` | Suíte principal (otimização, ferramentas, diagnóstico, visualizador/editor 3D e utilitários). |
| `otterswiss-player.exe` | Reprodutor de vídeo por GPU com shaders, equalizador e extrator FLAC. |
| `otterswiss-audio.exe` | Reprodutor de música retrô com analisador de espectro, equalizador e lista de reprodução. |

Ao abrir um arquivo de vídeo, áudio ou modelo 3D (`.stl`, `.obj`, `.glb`, `.gltf`), `otter_swiss.exe` o detecta e abre diretamente o reprodutor satélite correspondente ou a janela independente do visualizador 3D sem carregar a suíte completa. A interface inclui **8 idiomas** (ES, EN, PT, FR, DE, IT, JA, ZH) e temas visuais incluindo **Noite estrelada** com céu animado.

---

## 🚀 Módulos e Capacidades

1. **🛡️ Painel de Otimização Transacional:** Perfis adaptativos (`LowEnd`, `MidRange`, `HighEnd`), backup atômico obrigatório (`backup.json`), detecção de reinicialização pendente e ajustes opcionais (*opt-in*) com estado ao vivo no Registro.
2. **🔍 Inspetor Nativo de Hardware e Saúde de Discos (S.M.A.R.T. / NVMe):** CPU (P-Cores vs. E-Cores), SMBIOS (`RSMB`), GPU via DXGI e saúde NVMe/ATA S.M.A.R.T.
3. **🌡️ Monitor Térmico em Tempo Real:** Discos NVMe/SSD, GPUs NVIDIA (`nvml.dll`), GPUs AMD (`atiadlxx.dll`) e zonas ACPI.
4. **🧹 Limpador Seguro do Sistema:** Mitigação anti-TOCTOU por `HANDLE`, limpando temporários, caches, Windows Update e Lixeira sem tocar no Prefetch.
5. **🔲 Debloater Seguro do Windows:** Remoção AppX/UWP sem janelas de console e restauração em 1 clique.
6. **🌐 Otimizador de Rede e DNS:** Teste de latência ICMP/TCP:53 e aplicação via `SetInterfaceDnsSettings`.
7. **📦 App Store e Runtimes:** Catálogo verificado por SHA-256 / Authenticode e apps UWP via `winget msstore` com des-elevação de token.
8. **🗑️ Desinstalador Profundo:** Inventário `HKLM`/`HKCU`, cálculo real de tamanho em disco e limpeza de resíduos.
9. **🗜️ Arquivador Open-Source:** Compressão e extração nativa para **ZIP**, **7Z** e **TAR.GZ** pelo menu de contexto do Windows.
10. **🔄 Auto-Atualizador do GitHub Releases:** Verificação HTTPS nativa e download verificado.
11. **🚀 Gerenciador de Inicialização:** `Run`/`RunOnce`, pastas Startup, tarefas agendadas, serviços e assinatura Authenticode.
12. **📊 Analisador de Espaço e Duplicados:** Varredura paralela ignorando reparse points, **Treemap**, pipeline de 3 estágios (tamanho → 16 KB → SHA-256) e exclusão para a Lixeira.
13. **📈 Monitor de Processos e Conexões ao Vivo:** CPU %, RAM, taxa de I/O, proteção anti-BSoD e sockets TCP/UDP.
14. **🎬 Reprodutor Satélite GPU (`otterswiss-player.exe`):** `libmpv` por GPU, SmoothMotion por GPU (`Oversample` / `Mitchell`) e **RIFE ao vivo** via VapourSynth portátil (`<exe>\vs\`, opção `720p`, bloqueio HDR e fallback automático para `Oversample` via watchdog de progresso real) e interpolação offline opcional com RIFE NCNN (Vulkan, `.mkv`), shaders estilo FSR (inspirado em AMD FidelityFX CAS, MIT) e estilo Anime4K, equalizador de 10 bandas e extrator FLAC.
15. **🧰 Saúde e Reparo do Sistema (`Ferramentas`):** Pontos de restauração nativos (`srclient.dll`), `DISM`, `SFC /scannow`, reset de rede e `powercfg /requests`.
16. **🎵 Reprodutor de Música Retrô (`otterswiss-audio.exe`):** Display LCD âmbar, analisador de espectro de 16 bandas, EQ de 10 bandas e lista de reprodução.
17. **🧊 Visualizador e Editor 3D Offline (`--viewer3d`):** Janela independente para `.stl` (ASCII e binário), `.obj`, `.glb` e `.gltf` com WebGL2, modos de sombreamento, grade/eixos, rotação/escala/translação, inversão de normais e salvamento local (**Salvar** / **Salvar como…**), integrado ao menu de contexto e «Abrir com» do Windows 11.

---

## 🛡️ Filosofia Anti-Placebo

O OtterSwiss **NÃO** desativa a compressão de memória, nem o arquivo de paginação, nem altera `HPET`, nem degrada o TCP Auto-Tuning, nem desabilita o Windows Defender.

---

## 🛠️ Compilação e Desenvolvimento

Requer [Rust 1.93+](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`), `libmpv-2.dll` (LGPL x64) junto ao executável para multimídia e opcionalmente [Inno Setup 6+](https://jrsoftware.org/isdl.php).

```powershell
git clone https://github.com/Kurobanyi/OtterSwiss.git
cd OtterSwiss
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

---

## 📄 Licença

Distribuído sob a licença [MIT](LICENSE).
