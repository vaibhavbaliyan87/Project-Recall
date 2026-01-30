# Project Recall

**Local AI-Powered Screen Memory**

Project Recall is a privacy-first desktop application that captures and remembers your screen activity, allowing you to search and recall anything you've seen on your computer - all processed locally without sending data to the cloud.

The 3B parameter LLM runs smoothly on most modern machines. Response times will scale based on your available system RAM and whether background screenshot capture is actively running.

## Features

- **Background Screenshot Capture** - Captures your screen every 2 seconds
- **SHA256 Deduplication** - Skips duplicate screenshots to save space
- **State Management** - Atomic boolean state for video recording mode
- **Image Optimization** - 1080p grayscale compression for efficient storage
- **Modern UI** - Clean, dark-themed interface with status indicators
- **Tesseract OCR** - Extracts text from every screenshot automatically
- **Vector Embeddings** - Converts text to 384-dimensional vectors using fastembed
- **SQLite Database** - Persistent storage for screenshots and metadata
- **Semantic Search** - Find screenshots using natural language queries
- **Cosine Similarity** - Intelligent ranking of search results
- **Settings Page** - Configure LLM model and preferences
- **Dynamic AppData** - All data stored in system AppData directory
- **FFmpeg Video Recording** - Record screen as MP4 with one click
- **Local LLM Integration** - Run LLaMA models locally with Candle
- **RAG Pipeline** - Retrieval-Augmented Generation with keyword + vector search
- **Streaming Chat UI** - Real-time streaming responses in chat interface
- **Conversation History** - Multi-turn conversations with context

## Architecture

```
┌──────────────────────────────────────────────────────────────────┐
│                        Project Recall                            │
├──────────────────────────────────────────────────────────────────┤
│  Frontend (Next.js)              │  Backend (Tauri/Rust)         │
│  ┌────────────────────────┐      │  ┌──────────────────────────┐ │
│  │   React Components     │◄─────┼──│   Tauri Commands         │ │
│  │   - Home (Search+Chat) │      │  │   - toggle_recording     │ │
│  │   - Settings Page      │      │  │   - search_screenshots   │ │
│  │   - MemoryCard         │      │  │   - init_ai / ask_ai     │ │
│  └────────────────────────┘      │  │   - get/save_settings    │ │
│                                  │  └──────────────────────────┘ │
│                                  │              │                │
│                                  │  ┌───────────▼───────────────┐│
│                                  │  │       AppState (Arc)      ││
│                                  │  │   - is_recording (Atomic) ││
│                                  │  │   - is_ai_busy (Atomic)   ││
│                                  │  │   - base_path (PathBuf)   ││
│                                  │  │   - model (TextEmbedding) ││
│                                  │  │   - llm (LocalAI)         ││
│                                  │  └───────────┬───────────────┘│
│                                  │              │                │
│  ┌───────────────────────────────┼──────────────▼───────────────┐│
│  │                    Data Pipeline                             ││
│  │  ┌─────────┐  ┌──────┐  ┌─────┐  ┌────────┐  ┌──────────────┐││
│  │  │ Screen  │->│ Hash │->│ OCR │->│ Embed  │->│   SQLite     │││
│  │  │ Capture │  │SHA256│  │ Text│  │ Vector │  │  history.db  │││
│  │  └─────────┘  └──────┘  └─────┘  └────────┘  └──────────────┘││
│  └──────────────────────────────────────────────────────────────┘│
│                                   │                              │
│  ┌────────────────────────────────┼─────────────────────────────┐│
│  │                    RAG Pipeline                              ││
│  │  ┌─────────┐  ┌──────────┐  ┌───────────┐  ┌────────────────┐││
│  │  │  User   │->│ Keyword  │->│ Retrieve  │->│   Generate     │││
│  │  │ Prompt  │  │ Extract  │  │ Context   │  │   Response     │││
│  │  └─────────┘  └──────────┘  └───────────┘  └────────────────┘││
│  └──────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────┘
```

## Tech Stack

| Layer | Technology |
|-------|------------|
| **Frontend** | Next.js 16, React 19, TypeScript, Tailwind CSS 4 |
| **Backend** | Rust, Tauri v2 |
| **Screen Capture** | xcap |
| **Hashing** | sha2 (SHA256) |
| **Image Processing** | image crate |
| **OCR** | rusty-tesseract (Tesseract) |
| **Embeddings** | fastembed (AllMiniLM-L6-V2) |
| **Database** | rusqlite (SQLite) |
| **Local LLM** | candle (GGUF models) |
| **Video Recording** | FFmpeg |
| **Icons** | lucide-react |

## Getting Started

### Prerequisites
- Node.js 18+
- Rust 1.77+
- Tesseract OCR installed on system
- FFmpeg installed on system
- Windows/macOS/Linux

### Installation

```bash
# Clone the repository
git clone https://github.com/vaibhavbaliyan87/project-recall.git
cd project-recall

# Install dependencies
npm install

# Run in development mode
npm run tauri dev

# Build for production
npm run tauri build
```

### Installing Dependencies

**Windows:**
```powershell
# Tesseract
choco install tesseract

# FFmpeg
choco install ffmpeg
```

**macOS:**
```bash
brew install tesseract ffmpeg
```

**Linux:**
```bash
sudo apt install tesseract-ocr ffmpeg
```

### Setting Up the LLM

1. Download a GGUF model (e.g., Llama-3.2-3B-Instruct.Q4_K_M.gguf)
2. Place it anywhere on your computer (e.g., `C:\models\` or your Downloads folder)
3. Copy the `tokenizer.json` to the same folder as the model
4. In the app, go to Settings and click "Browse" to select your `.gguf` model file

## Project Structure

```
project-recall/
├── src/
│   ├── app/
│   │   ├── page.tsx
│   │   ├── settings/
│   │   │   └── page.tsx
│   │   ├── layout.tsx
│   │   └── globals.css
│   └── components/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   └── ai.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
└── AppData/
    └── io.github.vaibhavbaliyan87.project-recall/
        ├── screenshots/
        ├── videos/
        ├── models/
        ├── history.db
        └── settings.json
```

## Search Examples

Try these natural language queries:
- "email from the dean"
- "code editor with python"
- "youtube video about rust"
- "browser with github"
- "terminal with npm install"

## Chat Examples

Ask the AI about your screen history:
- "What was I working on earlier today?"
- "Did I see any emails about the meeting?"
- "What code was I looking at recently?"
- "Summarize my browsing activity"

## Privacy

All data is processed and stored locally on your machine:
- Screenshots are saved to `AppData/Roaming/io.github.vaibhavbaliyan87.project-recall/screenshots/`
- Videos are saved to `AppData/Roaming/io.github.vaibhavbaliyan87.project-recall/videos/`
- Database is stored at `AppData/Roaming/io.github.vaibhavbaliyan87.project-recall/history.db`
- LLM runs entirely on your CPU - no cloud API calls
- **No data is ever sent to external servers**

## Performance

| Operation | Time |
|-----------|------|
| Screenshot capture | ~100ms |
| OCR processing | ~500ms |
| Vector embedding | ~50ms |
| SQLite insert | ~5ms |
| Semantic search | ~100ms |
| LLM token generation | ~100ms/token (CPU) |

## Roadmap

- [ ] GPU acceleration for LLM inference
- [ ] Multi-monitor support
- [ ] Audio transcription
- [ ] Calendar integration
- [ ] Browser history sync
- [ ] Mobile companion app

---

**Built for privacy-conscious productivity**

*Your memories, your machine, your control.*