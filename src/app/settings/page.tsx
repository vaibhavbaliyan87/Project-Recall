"use client";
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Save, ArrowLeft, Cpu, MessageSquare, Check, FolderOpen } from "lucide-react";
import Link from "next/link";

export default function SettingsPage() {
  const [modelName, setModelName] = useState("");
  const [promptStyle, setPromptStyle] = useState("default");
  const [status, setStatus] = useState("");
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    async function load() {
      try {
        const settings: { model_name: string; prompt_style: string } = await invoke("get_settings");
        setModelName(settings.model_name);
        setPromptStyle(settings.prompt_style);
      } catch (e) {
        console.error("Failed to load settings", e);
      }
    }
    load();
  }, []);

  async function browseModel() {
    try {
      const selected = await open({
        multiple: false,
        filters: [{
          name: "GGUF Model",
          extensions: ["gguf"]
        }]
      });
      if (selected && typeof selected === "string") {
        setModelName(selected);
      }
    } catch (e) {
      console.error("Failed to open file dialog", e);
    }
  }

  async function save() {
    setStatus("Saving...");
    setSaved(false);
    try {
      await invoke("save_settings", {
        settings: {
          model_name: modelName,
          prompt_style: promptStyle,
        },
      });
      setStatus("");
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } catch (e) {
      setStatus("Error saving");
      console.error(e);
    }
  }

  return (
    <div className="min-h-screen bg-[#050505] text-white font-sans">
      <header className="sticky top-0 z-50 bg-[#050505]/80 backdrop-blur-2xl border-b border-white/[0.04] px-5 py-4">
        <div className="max-w-2xl mx-auto flex items-center gap-4">
          <Link
            href="/"
            className="p-2 bg-neutral-900 rounded-lg hover:bg-neutral-800 text-neutral-500 hover:text-neutral-300 transition-all duration-200 border border-neutral-800"
          >
            <ArrowLeft size={16} />
          </Link>
          <h1 className="text-lg font-semibold text-neutral-200">Settings</h1>
        </div>
      </header>

      <main className="max-w-2xl mx-auto p-5 space-y-4">
        <div className="bg-neutral-900/50 p-5 rounded-xl border border-neutral-800/50">
          <div className="flex items-center gap-3 mb-4">
            <div className="p-2 rounded-lg bg-violet-500/10 text-violet-400">
              <Cpu size={16} />
            </div>
            <div>
              <h2 className="text-sm font-semibold text-neutral-200">Model</h2>
              <p className="text-xs text-neutral-500">Select the AI model file (.gguf)</p>
            </div>
          </div>
          <label className="block text-xs text-neutral-500 mb-2 uppercase tracking-wider font-medium">
            Model Path
          </label>
          <div className="flex gap-2">
            <input
              type="text"
              value={modelName}
              onChange={(e) => setModelName(e.target.value)}
              className="flex-1 bg-neutral-900 border border-neutral-800 rounded-lg p-3 text-sm text-neutral-200 focus:border-neutral-700 focus:ring-1 focus:ring-neutral-700 outline-none transition-all duration-200 font-mono truncate"
              placeholder="Click Browse to select a model..."
              readOnly
            />
            <button
              onClick={browseModel}
              className="flex items-center gap-2 px-4 py-2 bg-neutral-700 hover:bg-neutral-600 text-white rounded-lg text-sm font-medium transition-all duration-200"
            >
              <FolderOpen size={16} />
              Browse
            </button>
          </div>
          {modelName && (
            <p className="mt-2 text-xs text-neutral-500 truncate" title={modelName}>
              {modelName.split(/[/\\]/).pop()}
            </p>
          )}
        </div>

        <div className="bg-neutral-900/50 p-5 rounded-xl border border-neutral-800/50">
          <div className="flex items-center gap-3 mb-4">
            <div className="p-2 rounded-lg bg-emerald-500/10 text-emerald-400">
              <MessageSquare size={16} />
            </div>
            <div>
              <h2 className="text-sm font-semibold text-neutral-200">Response Style</h2>
              <p className="text-xs text-neutral-500">Customize AI behavior</p>
            </div>
          </div>
          <label className="block text-xs text-neutral-500 mb-2 uppercase tracking-wider font-medium">
            Template
          </label>
          <select
            value={promptStyle}
            onChange={(e) => setPromptStyle(e.target.value)}
            className="w-full bg-neutral-900 border border-neutral-800 rounded-lg p-3 text-sm text-neutral-200 focus:border-neutral-700 focus:ring-1 focus:ring-neutral-700 outline-none transition-all duration-200 appearance-none cursor-pointer"
          >
            <option value="default">Default - Balanced responses</option>
            <option value="concise">Concise - Brief and direct</option>
            <option value="creative">Creative - Exploratory</option>
          </select>
        </div>

        <div className="flex justify-end items-center gap-3 pt-2">
          {status && <span className="text-sm text-neutral-500">{status}</span>}
          <button
            onClick={save}
            className={`flex items-center gap-2 px-5 py-2.5 rounded-lg text-sm font-medium transition-all duration-200 ${
              saved
                ? "bg-emerald-500/10 text-emerald-400 border border-emerald-500/20"
                : "bg-neutral-700 hover:bg-neutral-600 text-white"
            }`}
          >
            {saved ? <Check size={16} /> : <Save size={16} />}
            {saved ? "Saved" : "Save Changes"}
          </button>
        </div>
      </main>
    </div>
  );
}