"use client";
import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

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
    <div className="min-h-screen bg-[#050505] text-white flex items-center justify-center">
      <div className="text-center">
        <h1 className="text-4xl font-bold mb-4">Project Recall</h1>
        <p className="text-neutral-400 mb-6">State Manager Active</p>
        
        <button
          onClick={toggleRecording}
          className={`px-6 py-3 rounded-lg font-semibold transition-all duration-200 ${
            isRecording
              ? "bg-red-600 hover:bg-red-500 text-white"
              : "bg-neutral-800 hover:bg-neutral-700 text-neutral-200"
          }`}
        >
          {isRecording ? "Recording Video..." : "Start Video Mode"}
        </button>
        
        <p className="text-neutral-600 text-sm mt-4">
          {isRecording 
            ? "Screenshots are paused while video recording." 
            : "Screenshots are being captured every 2 seconds."}
        </p>
      </div>
    </div>
  );
}