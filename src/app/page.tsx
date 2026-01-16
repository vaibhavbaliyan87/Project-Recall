"use client";
import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Circle, Settings } from "lucide-react";

export default function Home() {
  const [isRecording, setIsRecording] = useState(false);

  async function toggleRecording() {
    try {
      const newState = await invoke("toggle_recording_state");
      setIsRecording(newState as boolean);
    } catch (e) {
      console.error("Failed to toggle recording:", e);
    }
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
          
          <button className="p-2 bg-neutral-900 rounded-lg hover:bg-neutral-800 text-neutral-500 hover:text-neutral-300 transition-all duration-200 border border-neutral-800">
            <Settings size={16} />
          </button>
        </div>
      </header>

      <main className="flex-1 flex flex-col items-center justify-center p-6 pt-20 max-w-2xl mx-auto w-full">
        <div className="text-center">
          <h1 className="text-3xl font-bold mb-4">Project Recall</h1>
          <p className="text-neutral-400 mb-2">
            {isRecording 
              ? "Video recording mode active. Screenshots paused." 
              : "Capturing screenshots every 2 seconds."}
          </p>
          <p className="text-neutral-600 text-sm">
            Images are resized to 1080p grayscale for optimal storage.
          </p>
        </div>
      </main>

      <footer className="py-4 text-center text-xs text-neutral-700 border-t border-neutral-900">
        Local AI · Private · Secure
      </footer>
    </div>
  );
}