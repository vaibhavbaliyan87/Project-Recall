"use client";

export default function Home() {
  return (
    <div className="min-h-screen bg-[#050505] text-white flex items-center justify-center">
      <div className="text-center">
        <h1 className="text-4xl font-bold mb-4">Project Recall</h1>
        <p className="text-neutral-400 mb-2">Smart screenshot capture with deduplication!</p>
        <p className="text-neutral-600 text-sm">Idle screens are automatically skipped using SHA256 hashing.</p>
      </div>
    </div>
  );
}