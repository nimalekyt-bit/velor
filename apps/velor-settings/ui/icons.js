// Velor custom icon language: prism-cut geometry, soft filled facets and luminous round caps.
// Every glyph is hand-built for Velor (no third-party icon pack) on a 24px grid.
(() => {
  const S = (body, sw = 1.8) =>
    `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${sw}" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;

  window.VELOR_ICONS = {
    palette: S(`<path d="M12 2.8 4.6 7.1v9.8L12 21.2l7.4-4.3V7.1L12 2.8Z" fill="currentColor" fill-opacity=".14"/><path d="M12 2.8v18.4M4.6 7.1 12 11.6l7.4-4.5M12 11.6v9.6"/><circle cx="12" cy="11.6" r="1.5" fill="currentColor" stroke="none"/>`),
    image: S(`<rect x="3" y="4" width="18" height="16" rx="4.2" fill="currentColor" fill-opacity=".1"/><circle cx="8.4" cy="9.2" r="1.7" fill="currentColor" stroke="none"/><path d="m4 16.6 4.6-4.2a1.6 1.6 0 0 1 2.2 0l3.4 3.2 1.8-1.6a1.6 1.6 0 0 1 2.1 0L20 15.7"/>`),
    dock: S(`<rect x="2.5" y="13" width="19" height="7.2" rx="3.6" fill="currentColor" fill-opacity=".16"/><circle cx="7" cy="16.6" r="1.15" fill="currentColor" stroke="none"/><circle cx="12" cy="16.6" r="1.15" fill="currentColor" stroke="none"/><circle cx="17" cy="16.6" r="1.15" fill="currentColor" stroke="none"/><path d="M7 9.4c1.7-1.5 3.4-2.3 5-2.3s3.3.8 5 2.3" opacity=".6"/>`),
    sparkles: S(`<path d="M11 2.6c.8 4.4 2.4 6.2 6.9 7-4.5.8-6.1 2.6-6.9 7-.8-4.4-2.4-6.2-6.9-7 4.5-.8 6.1-2.6 6.9-7Z" fill="currentColor" fill-opacity=".2"/><path d="M18.4 14.6c.35 1.8 1 2.5 2.7 2.85-1.7.35-2.35 1.05-2.7 2.85-.35-1.8-1-2.5-2.7-2.85 1.7-.35 2.35-1.05 2.7-2.85Z"/>`),
    monitor: S(`<rect x="2.5" y="3.5" width="19" height="13" rx="3.2" fill="currentColor" fill-opacity=".12"/><path d="M8.5 20.5h7M12 16.5v4M6.4 8.6c2-1.4 4-2 5.6-2s3.6.6 5.6 2" opacity=".65"/>`),
    sliders: S(`<path d="M7 3.5v17M12 3.5v17M17 3.5v17" opacity=".5"/><circle cx="7" cy="9" r="2.4" fill="currentColor" stroke="none"/><circle cx="12" cy="15.4" r="2.4" fill="currentColor" stroke="none"/><circle cx="17" cy="7.6" r="2.4" fill="currentColor" stroke="none"/>`),
    search: S(`<circle cx="10.6" cy="10.6" r="6.4" fill="currentColor" fill-opacity=".1"/><path d="m15.4 15.4 4.6 4.6M7.6 10.6a3 3 0 0 1 3-3"/>`, 1.9),
    clear: S(`<path d="m6.5 6.5 11 11m0-11-11 11" stroke-width="1.8"/><circle cx="12" cy="12" r="9.1" opacity=".18"/>`,1.6),
    folder: S(`<path d="M3 7.2A2.2 2.2 0 0 1 5.2 5h3.5l2 2.2h8.1A2.2 2.2 0 0 1 21 9.4v7.4a2.2 2.2 0 0 1-2.2 2.2H5.2A2.2 2.2 0 0 1 3 16.8V7.2Z" fill="currentColor" fill-opacity=".12"/><path d="M3 10.2h18" opacity=".5"/>`),
    rotate: S(`<path d="M20 12a8 8 0 1 1-2.4-5.7"/><path d="M20 4.2v4.6h-4.6"/><circle cx="12" cy="12" r="1.6" fill="currentColor" stroke="none"/>`),
    check: S(`<path d="m4.6 12.6 4.6 4.6L19.6 6.8"/>`, 2.6),
    ban: S(`<circle cx="12" cy="12" r="8.4" fill="currentColor" fill-opacity=".08"/><path d="m6.2 6.2 11.6 11.6"/>`),
    waves: S(`<path d="M2.5 8c2.4 0 2.4-2.2 4.8-2.2S9.7 8 12 8s2.3-2.2 4.7-2.2S19.1 8 21.5 8"/><path d="M2.5 13c2.4 0 2.4-2.2 4.8-2.2s2.4 2.2 4.7 2.2 2.3-2.2 4.7-2.2 2.4 2.2 4.8 2.2" opacity=".65"/><path d="M2.5 18c2.4 0 2.4-2.2 4.8-2.2s2.4 2.2 4.7 2.2 2.3-2.2 4.7-2.2 2.4 2.2 4.8 2.2" opacity=".4"/>`),
    rain: S(`<path d="M6.6 14.6A5.2 5.2 0 0 1 8 4.4a6.3 6.3 0 0 1 11.7 3.4 3.7 3.7 0 0 1-.8 7.3H6.6Z" fill="currentColor" fill-opacity=".12"/><path d="m8.2 18.2-.9 2.3M12.4 17.6l-.9 2.9M16.6 18.2l-.9 2.3"/>`),
    moon: S(`<path d="M13.4 3.2a8.4 8.4 0 1 0 7.4 11.5A6.8 6.8 0 0 1 13.4 3.2Z" fill="currentColor" fill-opacity=".14"/><path d="M18.2 3.2v3.4M16.5 4.9h3.4"/>`),
    sun: S(`<circle cx="12" cy="12" r="4.1" fill="currentColor" fill-opacity=".2"/><path d="M12 2.6v2.2M12 19.2v2.2M4.9 4.9l1.6 1.6M17.5 17.5l1.6 1.6M2.6 12h2.2M19.2 12h2.2M4.9 19.1l1.6-1.6M17.5 6.5l1.6-1.6"/>`),
    wifi: S(`<path d="M4.2 12.4a11 11 0 0 1 15.6 0M7.4 15.8a6.4 6.4 0 0 1 9.2 0"/><circle cx="12" cy="19.2" r="1.25" fill="currentColor" stroke="none"/>`, 1.9),
    volume: S(`<path d="M10.8 5.2 6.4 9H3.2v6h3.2l4.4 3.8V5.2Z" fill="currentColor" fill-opacity=".16"/><path d="M15 8.6a5 5 0 0 1 0 6.8M17.8 6a8.6 8.6 0 0 1 0 12"/>`),
    zap: S(`<path d="M13.4 2.6 4.2 13.6h6.4l-1 7.8 9.2-11h-6.4l1-7.8Z" fill="currentColor" fill-opacity=".16"/>`),
    music: S(`<path d="M9.4 17.6V5.8l10-2v11.4" /><circle cx="6.6" cy="17.8" r="2.9" fill="currentColor" fill-opacity=".16"/><circle cx="16.6" cy="15.4" r="2.9" fill="currentColor" fill-opacity=".16"/>`),
    eye: S(`<path d="M2.6 12S6 5.8 12 5.8 21.4 12 21.4 12 18 18.2 12 18.2 2.6 12 2.6 12Z" fill="currentColor" fill-opacity=".1"/><circle cx="12" cy="12" r="3" fill="currentColor" fill-opacity=".24"/>`),
    shield: S(`<path d="M12 2.6 4.6 5.6v6.1c0 4.6 3.1 8 7.4 9.7 4.3-1.7 7.4-5.1 7.4-9.7V5.6L12 2.6Z" fill="currentColor" fill-opacity=".14"/><path d="m8.8 11.9 2.3 2.4 4.2-4.5"/>`),
    layers: S(`<path d="M12 2.8 2.8 7.6 12 12.4l9.2-4.8L12 2.8Z" fill="currentColor" fill-opacity=".18"/><path d="m2.8 12.2 9.2 4.8 9.2-4.8M2.8 16.6 12 21.4l9.2-4.8"/>`),
    gauge: S(`<path d="M3.2 18.4a9.4 9.4 0 1 1 17.6 0" fill="currentColor" fill-opacity=".08"/><path d="m12 14.2 4.4-4.6"/><circle cx="12" cy="14.4" r="1.7" fill="currentColor" stroke="none"/>`),
    droplet: S(`<path d="M12 2.8c3.4 3.9 6.6 7.1 6.6 11a6.6 6.6 0 1 1-13.2 0c0-3.9 3.2-7.1 6.6-11Z" fill="currentColor" fill-opacity=".16"/><path d="M9 13.6a3.2 3.2 0 0 0 2.4 3.4"/>`),
    cursor: S(`<path d="M5.2 3.8 19 11.4l-6.2 1.8-2.4 6.2L5.2 3.8Z" fill="currentColor" fill-opacity=".16"/>`),
    camera: S(`<path d="M8.6 6.2 10 4h4l1.4 2.2H19a2.2 2.2 0 0 1 2.2 2.2v9.4A2.2 2.2 0 0 1 19 20H5a2.2 2.2 0 0 1-2.2-2.2V8.4A2.2 2.2 0 0 1 5 6.2h3.6Z" fill="currentColor" fill-opacity=".1"/><circle cx="12" cy="13" r="3.6" fill="currentColor" fill-opacity=".2"/>`),
    shapes: S(`<rect x="3" y="3" width="8.4" height="8.4" rx="2.8" fill="currentColor" fill-opacity=".16"/><circle cx="17" cy="17" r="4.2" fill="currentColor" fill-opacity=".12"/><path d="M13.4 3.8h6.8v6.8" opacity=".55"/>`),
    globe: S(`<circle cx="12" cy="12" r="9" fill="currentColor" fill-opacity=".08"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>`),
    opacity: S(`<circle cx="9" cy="12" r="5.6" fill="currentColor" fill-opacity=".32"/><circle cx="15" cy="12" r="5.6" fill="currentColor" fill-opacity=".08"/>`),
    blur: S(`<rect x="3" y="3" width="18" height="18" rx="5" fill="currentColor" fill-opacity=".08"/><circle cx="9" cy="10" r="2.4" fill="currentColor" fill-opacity=".4" stroke="none"/><circle cx="14.6" cy="13.6" r="3.1" fill="currentColor" fill-opacity=".24" stroke="none"/><path d="M6.4 17.4h11.2" opacity=".5"/>`),
    radius: S(`<path d="M4 20V10a6 6 0 0 1 6-6h10" stroke-width="2.2"/><path d="M4 20h16V10" opacity=".45" stroke-dasharray="2.4 3.2"/>`),
    prism: S(`<path d="M12 3 3.4 19h17.2L12 3Z" fill="currentColor" fill-opacity=".12"/><path d="M2.4 12h6.2M15.4 10.2 21.6 8M15.6 12h6M15.4 13.8 21.6 16" opacity=".8"/>`),
    bloom: S(`<circle cx="12" cy="12" r="3.2" fill="currentColor" fill-opacity=".4" stroke="none"/><path d="M12 3.2v3M12 17.8v3M3.2 12h3M17.8 12h3M5.8 5.8l2.1 2.1M16.1 16.1l2.1 2.1M18.2 5.8l-2.1 2.1M7.9 16.1l-2.1 2.1"/>`),
    interact: S(`<path d="M9 11.4V5.6a1.6 1.6 0 0 1 3.2 0v5.2M12.2 10.6V4.4a1.6 1.6 0 0 1 3.2 0v6.4M15.4 11.2a1.6 1.6 0 0 1 3.2 0v3.6c0 3.9-2.6 6.4-6.2 6.4-2.8 0-4.3-1.2-5.6-3.6L4.6 13a1.5 1.5 0 0 1 2.6-1.5L9 14.4" fill="currentColor" fill-opacity=".1"/>`),
    tint: S(`<path d="M12 3.4c3.1 3.6 6 6.6 6 10.2a6 6 0 1 1-12 0c0-3.6 2.9-6.6 6-10.2Z" fill="currentColor" fill-opacity=".34"/><path d="M9.2 14.2a3 3 0 0 0 2.2 3.1"/>`),
    chevronRight: S(`<path d="m9 5.5 6.5 6.5L9 18.5" stroke-width="2"/><path d="M3.5 12h11" opacity=".3"/>`),
    compass: S(`<circle cx="12" cy="12" r="9" fill="currentColor" fill-opacity=".075"/><path d="m15.9 8.1-2.2 5.6-5.6 2.2 2.2-5.6 5.6-2.2Z" fill="currentColor" fill-opacity=".18"/><path d="m15.9 8.1-5.6 2.2-2.2 5.6 7.8-7.8Z" fill="currentColor" fill-opacity=".52"/><circle cx="12" cy="12" r=".85" fill="currentColor" stroke="none"/>`),
    waveform: S(`<path d="M3.2 12h2.2l1.7-5.5 3.3 11 2.5-8.2 2.1 5.8 1.5-3.1h4.3" stroke-width="1.8"/><path d="M3.2 18.8h17.6" opacity=".3"/>`),
    terminal: S(`<rect x="3" y="4.2" width="18" height="15.6" rx="4" fill="currentColor" fill-opacity=".075"/><path d="m7.3 9 3 3-3 3M13 15h4" stroke-width="1.8"/><path d="M4.4 7.5h15.2" opacity=".3"/>`),
    envelope: S(`<rect x="3" y="5.2" width="18" height="13.6" rx="3.4" fill="currentColor" fill-opacity=".075"/><path d="m4 7 8 6 8-6M4.2 17l5.1-4M19.8 17l-5.1-4" stroke-width="1.6"/>`),
    velorMark: S(`<path d="m4 5 8 14 8-14" stroke-width="2.2"/><path d="m8.2 5 3.8 6.5L15.8 5" opacity=".42"/><path d="M8 19h8" opacity=".38"/>`),
    container: S(`<path d="m12 3.5 7.4 4.1v8.8L12 20.5l-7.4-4.1V7.6L12 3.5Z" fill="currentColor" fill-opacity=".08"/><path d="M12 3.5v8.4m7.4-4.3L12 11.9 4.6 7.6M12 11.9v8.6" opacity=".82"/><path d="m8 5.7 7.5 4.1" opacity=".36"/>`),
    application: S(`<rect x="4" y="3.8" width="16" height="16.4" rx="4" fill="currentColor" fill-opacity=".08"/><path d="M8 8h8m-8 4h8m-8 4h5" opacity=".76"/><circle cx="17.5" cy="16.5" r="2" fill="currentColor" fill-opacity=".35"/>`),
    orbit: S(`<circle cx="12" cy="12" r="2.6" fill="currentColor" fill-opacity=".25"/><ellipse cx="12" cy="12" rx="9" ry="4.5" transform="rotate(-32 12 12)"/><path d="M19.7 6.8c1.4 2.5-.1 7.2-3.7 10.4S8.2 21.6 5.3 20" opacity=".46"/>`),
  };

  // Hand-drawn Velor glyphs in restrained, material-tinted glass shells.
  window.VELOR_APP_TILES = [
    { match: ["docker"], name: "Docker Desktop", color: "#9bd7ff", glyph: "container" },
    { match: ["firefox"], name: "Firefox", color: "#d5b3ff", glyph: "orbit" },
    { match: ["msedge", "microsoft edge"], name: "Microsoft Edge", color: "#91dfe2", glyph: "compass" },
    { match: ["obsidian"], name: "Obsidian", color: "#c6aeff", glyph: "layers" },
    { match: ["code.exe", "visual studio code"], name: "Visual Studio Code", color: "#9ad1ff", glyph: "terminal" },
    { match: ["opera"], name: "Opera GX", color: "#ffbacf", glyph: "orbit" },
    { match: [], name: "Application", color: "#c2dbef", glyph: "application" },
  ];
})();
