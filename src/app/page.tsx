"use client";
import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Circle, Settings, Search, Loader2, Send, Power, Cpu, Bot, User } from "lucide-react";
import Link from "next/link";

interface SearchResult {
  id: number;
  file_path: string;
  timestamp: string;
  ocr_text: string | null;
  score: number;
  image_base64: string | null;
}

interface ChatMessage {
  role: "user" | "assistant";
  content: string;
}

export default function Home() {
  const [isRecording, setIsRecording] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<SearchResult[]>([]);
  const [isSearching, setIsSearching] = useState(false);
  
  const [aiStatus, setAiStatus] = useState<"idle" | "loading" | "ready" | "error">("idle");
  const [statusMsg, setStatusMsg] = useState("AI not loaded");
  const [chatMessages, setChatMessages] = useState<ChatMessage[]>([]);
  const [chatInput, setChatInput] = useState("");
  const [isThinking, setIsThinking] = useState(false);
  const [streamingResponse, setStreamingResponse] = useState("");
  
  const streamingRef = useRef("");

  useEffect(() => {
    let unlistenToken: (() => void) | undefined;
    let unlistenDone: (() => void) | undefined;

    async function setupListeners() {
      unlistenToken = await listen<string>("ai_token", (event) => {
        streamingRef.current += event.payload;
        setStreamingResponse(streamingRef.current);
      });

      unlistenDone = await listen("ai_done", () => {
        const finalResponse = streamingRef.current;
        
        streamingRef.current = "";
        setStreamingResponse("");
        setIsThinking(false);
        
        if (finalResponse) {
          setChatMessages(msgs => [...msgs, { role: "assistant", content: finalResponse }]);
        }
      });
    }

    setupListeners();

    return () => {
      if (unlistenToken) unlistenToken();
      if (unlistenDone) unlistenDone();
    };
  }, []);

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

  async function loadAi() {
    setAiStatus("loading");
    setStatusMsg("Loading AI model...");
    try {
      const result = await invoke("init_ai");
      console.log(result);
      setAiStatus("ready");
      setStatusMsg("AI ready");
    } catch (e) {
      console.error("Failed to load AI:", e);
      setAiStatus("error");
      setStatusMsg("Failed to load AI: " + e);
    }
  }

  async function sendChat() {
    if (!chatInput.trim() || isThinking || aiStatus !== "ready") return;
    
    const userMessage = chatInput;
    setChatInput("");
    setChatMessages(msgs => [...msgs, { role: "user", content: userMessage }]);
    setIsThinking(true);
    streamingRef.current = "";
    setStreamingResponse("");

    try {
      await invoke("ask_ai", { prompt: userMessage });
    } catch (e) {
      console.error("Chat failed:", e);
      setChatMessages(msgs => [...msgs, { role: "assistant", content: "Error: " + e }]);
      setIsThinking(false);
    }
  }

  return (
    <div className="min-h-screen bg-[#050505] text-white font-sans flex flex-col">
      <header className="fixed top-0 left-0 w-full z-50 bg-[#050505]/80 backdrop-blur-2xl border-b border-white/[0.04] h-14 flex items-center px-5 justify-between">
        <div className="flex items-center gap-2.5">
          <div className="relative">
            <div className={`w-2 h-2 rounded-full ${aiStatus === "ready" ? "bg-emerald-500" : isRecording ? "bg-red-500" : "bg-neutral-600"}`} />
            {aiStatus === "ready" && (
              <div className="absolute inset-0 w-2 h-2 rounded-full bg-emerald-500 animate-ping opacity-75" />
            )}
          </div>
          <span className="font-semibold text-sm tracking-tight text-neutral-200">recall</span>
        </div>
        
        <div className="flex items-center gap-2">
          <button
            onClick={toggleRecording}
            disabled={isThinking || aiStatus === "loading"}
            className={`flex items-center gap-2 px-3.5 py-1.5 rounded-lg text-xs font-medium transition-all duration-200 ${
              isThinking || aiStatus === "loading"
                ? "opacity-40 cursor-not-allowed bg-neutral-900 text-neutral-600"
                : isRecording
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

      <main className="flex-1 flex flex-col p-6 pt-20 pb-4 max-w-4xl mx-auto w-full">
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
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4 mb-6">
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

        <div className="flex-1 flex flex-col bg-neutral-900/30 border border-neutral-800/50 rounded-xl overflow-hidden">
          <div className="p-4 border-b border-neutral-800/50 flex items-center justify-between">
            <div className="flex items-center gap-3">
              <div className={`p-2 rounded-lg ${
                aiStatus === "ready" ? "bg-emerald-500/10 text-emerald-400" :
                aiStatus === "loading" ? "bg-blue-500/10 text-blue-400" :
                aiStatus === "error" ? "bg-red-500/10 text-red-400" :
                "bg-neutral-800 text-neutral-500"
              }`}>
                <Cpu size={18} />
              </div>
              <div>
                <h2 className="text-sm font-semibold text-neutral-200">AI Assistant</h2>
                <p className="text-xs text-neutral-500">{statusMsg}</p>
              </div>
            </div>

            {aiStatus !== "ready" && (
              <button
                onClick={loadAi}
                disabled={aiStatus === "loading"}
                className="flex items-center gap-2 bg-neutral-800 hover:bg-neutral-700 disabled:opacity-50 disabled:cursor-not-allowed px-4 py-2 rounded-lg text-sm font-medium transition-all duration-200 text-neutral-200"
              >
                {aiStatus === "loading" ? (
                  <Loader2 size={14} className="animate-spin" />
                ) : (
                  <Power size={14} />
                )}
                {aiStatus === "loading" ? "Loading..." : "Load AI"}
              </button>
            )}
          </div>

          <div className="flex-1 overflow-y-auto p-4 space-y-4 min-h-[200px] max-h-[400px]">
            {chatMessages.length === 0 && !streamingResponse && !isThinking && (
              <div className="text-center py-8 text-neutral-600">
                <Bot size={32} className="mx-auto mb-2 opacity-50" />
                <p className="text-sm">Ask about your screen history</p>
                <p className="text-xs mt-1">e.g., "What was I working on today?"</p>
              </div>
            )}
            
            {chatMessages.map((msg, i) => (
              <div key={i} className={`flex gap-3 ${msg.role === "user" ? "justify-end" : "justify-start"}`}>
                {msg.role === "assistant" && (
                  <div className="w-8 h-8 rounded-lg bg-violet-500/10 flex items-center justify-center flex-shrink-0">
                    <Bot size={16} className="text-violet-400" />
                  </div>
                )}
                <div className={`max-w-[80%] p-3 rounded-xl text-sm ${
                  msg.role === "user" 
                    ? "bg-blue-600 text-white" 
                    : "bg-neutral-800 text-neutral-200"
                }`}>
                  <p className="whitespace-pre-wrap">{msg.content}</p>
                </div>
                {msg.role === "user" && (
                  <div className="w-8 h-8 rounded-lg bg-blue-500/10 flex items-center justify-center flex-shrink-0">
                    <User size={16} className="text-blue-400" />
                  </div>
                )}
              </div>
            ))}

            {(streamingResponse || isThinking) && (
              <div className="flex gap-3 justify-start">
                <div className="w-8 h-8 rounded-lg bg-violet-500/10 flex items-center justify-center flex-shrink-0">
                  <Bot size={16} className="text-violet-400" />
                </div>
                <div className="max-w-[80%] p-3 rounded-xl text-sm bg-neutral-800 text-neutral-200">
                  {streamingResponse ? (
                    <p className="whitespace-pre-wrap">{streamingResponse}</p>
                  ) : (
                    <p className="text-blue-400 animate-pulse">Thinking...</p>
                  )}
                </div>
              </div>
            )}
          </div>

          <div className="p-4 border-t border-neutral-800/50">
            <div className="relative">
              <input
                type="text"
                value={chatInput}
                onChange={(e) => setChatInput(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && sendChat()}
                placeholder={aiStatus === "ready" ? "Ask about your screen history..." : "Load AI first..."}
                disabled={aiStatus !== "ready" || isThinking}
                className="w-full bg-neutral-900 border border-neutral-800 rounded-xl py-3 pl-4 pr-12 text-sm text-white placeholder:text-neutral-600 focus:outline-none focus:border-neutral-700 focus:ring-1 focus:ring-neutral-700 transition-all duration-200 disabled:opacity-50 disabled:cursor-not-allowed"
              />
              <button
                onClick={sendChat}
                disabled={aiStatus !== "ready" || isThinking || !chatInput.trim()}
                className="absolute right-2 top-1/2 -translate-y-1/2 p-2 bg-violet-600 hover:bg-violet-500 disabled:bg-neutral-800 disabled:text-neutral-600 rounded-lg text-white transition-all duration-200"
              >
                {isThinking ? <Loader2 size={16} className="animate-spin" /> : <Send size={16} />}
              </button>
            </div>
          </div>
        </div>
      </main>

      <footer className="py-3 text-center text-xs text-neutral-700 border-t border-neutral-900">
        Local AI · Private · Secure
      </footer>
    </div>
  );
}