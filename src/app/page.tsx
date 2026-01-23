"use client";
import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Circle, Settings, Search, Loader2 } from "lucide-react";
import Link from "next/link";

interface SearchResult {
  id: number;
  file_path: string;
  timestamp: string;
  ocr_text: string | null;
  score: number;
  image_base64: string | null;
}

export default function Home() {
  const [isRecording, setIsRecording] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<SearchResult[]>([]);
  const [isSearching, setIsSearching] = useState(false);

  async function toggleRecording() {
    try {
      const newState = await invoke("toggle_recording_state");
      setIsRecording(newState as boolean);
    } catch (e) {
      console.error("Failed to toggle recording:", e);
    }
  }

  async function handleSearch() {
    if (!searchQuery.trim()) return;
    
    setIsSearching(true);
    try {
      const results = await invoke("search_screenshots", { query: searchQuery });
      setSearchResults(results as SearchResult[]);
    } catch (e) {
      console.error("Search failed:", e);
    }
    setIsSearching(false);
  }

  return (
    <div className="min-h-screen bg-[#050505] text-white font-sans flex flex-col">
      <header className="fixed top-0 left-0 w-full z-50 bg-[#050505]/80 backdrop-blur-2xl border-b border-white/[0.04] h-14 flex items-center px-5 justify-between">
        <div className="flex items-center gap-2.5">
          <div className="relative">
            <div className={`w-2 h-2 rounded-full ${isRecording ? "bg-red-500" : "bg-emerald-500"}`} />
            {!isRecording && (
              <div className="absolute inset-0 w-2 h-2 rounded-full bg-emerald-500 animate-ping opacity-75" />
            )}
          </div>
          <span className="font-semibold text-sm tracking-tight text-neutral-200">recall</span>
        </div>
        
        <div className="flex items-center gap-2">
          <button
            onClick={toggleRecording}
            className={`flex items-center gap-2 px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all duration-200 ${
              isRecording
                ? "bg-red-500/10 text-red-400 border border-red-500/20"
                : "bg-neutral-900 hover:bg-neutral-800 text-neutral-400 border border-neutral-800"
            }`}
          >
            <Circle size={8} className={isRecording ? "fill-current" : ""} />
            {isRecording ? "Recording" : "Record"}
          </button>
          
          <Link
            href="/settings"
            className="p-2 bg-neutral-900 rounded-lg hover:bg-neutral-800 text-neutral-500 hover:text-neutral-300 transition-all duration-200 border border-neutral-800"
          >
            <Settings size={16} />
          </Link>
        </div>
      </header>

      <main className="flex-1 flex flex-col p-6 pt-20 max-w-4xl mx-auto w-full">
        <div className="mb-6">
          <div className="relative">
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleSearch()}
              placeholder="Search your screen history..."
              className="w-full bg-neutral-900 border border-neutral-800 rounded-xl py-3.5 pl-4 pr-12 text-sm text-white placeholder:text-neutral-600 focus:outline-none focus:border-neutral-700 focus:ring-1 focus:ring-neutral-700 transition-all duration-200"
            />
            <button
              onClick={handleSearch}
              disabled={isSearching}
              className="absolute right-2 top-1/2 -translate-y-1/2 p-2 bg-neutral-700 hover:bg-neutral-600 disabled:bg-neutral-800 rounded-lg text-white transition-all duration-200"
            >
              {isSearching ? <Loader2 size={16} className="animate-spin" /> : <Search size={16} />}
            </button>
          </div>
        </div>

        {searchResults.length > 0 && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {searchResults.map((result) => (
              <div
                key={result.id}
                className="bg-neutral-900/50 border border-neutral-800/50 rounded-xl overflow-hidden"
              >
                {result.image_base64 && (
                  <img
                    src={result.image_base64}
                    alt="Screenshot"
                    className="w-full h-40 object-cover"
                  />
                )}
                <div className="p-4">
                  <div className="flex justify-between items-start mb-2">
                    <span className="text-xs text-neutral-500">{result.timestamp}</span>
                    <span className="text-xs text-emerald-400 bg-emerald-500/10 px-2 py-0.5 rounded">
                      {(result.score * 100).toFixed(0)}% match
                    </span>
                  </div>
                  {result.ocr_text && (
                    <p className="text-xs text-neutral-400 line-clamp-3">
                      {result.ocr_text.substring(0, 150)}...
                    </p>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}

        {searchResults.length === 0 && !isSearching && (
          <div className="text-center py-20">
            <h1 className="text-2xl font-bold mb-4">Project Recall</h1>
            <p className="text-neutral-400 mb-2">
              Search your screen history using natural language.
            </p>
            <p className="text-neutral-600 text-sm">
              Try: "email from the dean" or "mail regarding internship"
            </p>
          </div>
        )}
      </main>

      <footer className="py-4 text-center text-xs text-neutral-700 border-t border-neutral-900">
        Local AI · Private · Secure
      </footer>
    </div>
  );
}