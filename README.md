# Project Recall

**Local AI-Powered Screen Memory**

Project Recall is a privacy-first desktop application that captures and remembers your screen activity, allowing you to search and recall anything you've seen on your computer - all processed locally without sending data to the cloud.

1080p grayscale was chosen as a practical balance between recall quality and disk usage after higher resolutions proved wasteful.

## Features

### Week 1: The "Eye" (Smart Capture & State)
- **Background Screenshot Capture** - Captures your screen every 2 seconds
- **SHA256 Deduplication** - Skips duplicate screenshots to save space
- **State Management** - Atomic boolean state for video recording mode
- **Image Optimization** - 1080p grayscale compression for efficient storage
- **Modern UI** - Clean, dark-themed interface with status indicators

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      Project Recall                         │
├─────────────────────────────────────────────────────────────┤
│  Frontend (Next.js)         │  Backend (Tauri/Rust)         │
│  ┌─────────────────────┐    │  ┌─────────────────────────┐  │
│  │   React Components  │◄───┼──│   Tauri Commands        │  │
│  │   - Home Page       │    │  │   - toggle_recording    │  │
│  │   - Settings        │    │  │   - get_recording_state │  │
│  └─────────────────────┘    │  └─────────────────────────┘  │
│                             │              │                │
│                             │  ┌──────────▼───────────────┐ │
│                             │  │AppState (Arc<AtomicBool>)│ │
│                             │  │   - is_recording_video   │ │
│                             │  └──────────┬───────────────┘ │
│                             │              │                │
│                             │   ┌──────────▼──────────────┐ │
│                             │   │  Background Thread      │ │
│                             │   │  - xcap (screen capture)│ │
│                             │   │  - SHA256 (dedup)       │ │
│                             │   │  - Image processing     │ │
│                             │   └─────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
```

## Tech Stack

- **Frontend:** Next.js 16, React 19, TypeScript, Tailwind CSS 4
- **Backend:** Rust, Tauri v2
- **Screen Capture:** xcap
- **Hashing:** sha2 (SHA256)
- **Image Processing:** image crate

## Getting Started

### Prerequisites
- Node.js 18+
- Rust 1.77+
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

## Project Structure

```
project-recall/
├── src/                    # Next.js frontend
│   └── app/
│       ├── page.tsx        # Main page
│       ├── layout.tsx      # App layout
│       └── globals.css     # Global styles
├── src-tauri/              # Tauri/Rust backend
│   ├── src/
│   │   ├── main.rs         # Entry point
│   │   └── lib.rs          # Core logic
│   ├── Cargo.toml          # Rust dependencies
│   └── tauri.conf.json     # Tauri config
├── screenshots/            # Auto-generated screenshots (gitignored)
├── videos/                 # Auto-generated videos (gitignored)
└── models/                 # LLM models (gitignored)
```

## Privacy

All data is processed and stored locally on your machine. No screenshots or personal data are ever sent to external servers.

---

**Built for privacy-conscious productivity**