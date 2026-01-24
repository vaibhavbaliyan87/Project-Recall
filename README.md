# Project Recall

**Local AI-Powered Screen Memory**

Project Recall is a privacy-first desktop application that captures and remembers your screen activity, allowing you to search and recall anything you've seen on your computer - all processed locally without sending data to the cloud.

Tesseract was chosen over cloud OCR APIs for privacy reasons, even though accuracy suffers on stylized text and dark mode UIs.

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

## Architecture

```
┌──────────────────────────────────────────────────────────────────┐
│                        Project Recall                            │
├──────────────────────────────────────────────────────────────────┤
│  Frontend (Next.js)              │  Backend (Tauri/Rust)         │
│  ┌────────────────────────┐      │  ┌──────────────────────────┐ │
│  │   React Components     │◄────────│   Tauri Commands         │ │
│  │   - Home (Search)      │      │  │   - toggle_recording     │ │
│  │   - Settings Page      │      │  │   - get_recording_state  │ │
│  └────────────────────────┘      │  │   - search_screenshots   │ │
│                                  │  │   - get/save_settings    │ │
│                                  │  └───────────┬──────────────┘ │
│                                  │              │                │
│                                  │  ┌───────────▼───────────────┐│
│                                  │  │       AppState (Arc)      ││
│                                  │  │   - is_recording (Atomic) ││
│                                  │  │   - is_model_ready(Atomic)││
│                                  │  │   - base_path (PathBuf)   ││
│                                  │  │   - model (TextEmbedding) ││
│                                  │  └───────────┬───────────────┘│
│                                  │              │                │
│  ┌──────────────────────────────────────────────▼───────────────┐│
│  │                    Data Pipeline                             ││
│  │  ┌─────────┐  ┌──────┐  ┌─────┐  ┌────────┐  ┌──────────────┐││
│  │  │ Screen  │->│ Hash │->│ OCR │->│ Embed  │->│   SQLite     │││
│  │  │ Capture │  │SHA256│  │ Text│  │ Vector │  │  history.db  │││
│  │  └─────────┘  └──────┘  └─────┘  └────────┘  └──────────────┘││
│  └──────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────┘
```

## Tech Stack

- **Frontend:** Next.js 16, React 19, TypeScript, Tailwind CSS 4
- **Backend:** Rust, Tauri v2
- **Screen Capture:** xcap
- **Hashing:** sha2 (SHA256)
- **Image Processing:** image crate
- **OCR:** rusty-tesseract (Tesseract)
- **Embeddings:** fastembed (AllMiniLM-L6-V2)
- **Database:** rusqlite (SQLite)
- **Icons:** lucide-react

## Getting Started

### Prerequisites
- Node.js 18+
- Rust 1.77+
- Tesseract OCR installed on system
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

### Installing Tesseract

**Windows:**
```powershell
# Using Chocolatey
choco install tesseract
```

**macOS:**
```bash
brew install tesseract
```

**Linux:**
```bash
sudo apt install tesseract-ocr
```

## Project Structure

```
project-recall/
├── src/                    # Next.js frontend
│   └── app/
│       ├── page.tsx        # Main page with search
│       ├── settings/
│       │   └── page.tsx    # Settings page
│       ├── layout.tsx      # App layout
│       └── globals.css     # Global styles
├── src-tauri/              # Tauri/Rust backend
│   ├── src/
│   │   ├── main.rs         # Entry point
│   │   └── lib.rs          # Core logic (OCR, Embeddings, Search)
│   ├── Cargo.toml          # Rust dependencies
│   └── tauri.conf.json     # Tauri config
└── AppData/                # Runtime data (auto-created)
    └── io.github.vaibhavbaliyan87.project-recall/
        ├── screenshots/    # Captured screenshots
        ├── history.db      # SQLite database
        └── settings.json   # User preferences
```

## Search Examples

Try these natural language queries:
- "email from the dean"
- "code editor with python"
- "youtube video about rust"
- "browser with github"
- "terminal with npm install"

## Privacy

All data is processed and stored locally on your machine:
- Screenshots are saved to `AppData/Roaming/io.github.vaibhavbaliyan87.project-recall/screenshots/`
- Database is stored at `AppData/Roaming/io.github.vaibhavbaliyan87.project-recall/history.db`
- No data is ever sent to external servers

---

**Built for privacy-conscious productivity**