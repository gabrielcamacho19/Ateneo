// Web Audio API waveform visualizer, SpeechRecognition + MediaRecorder capture,
// synthesized focus ambient sounds (brown noise / rain), and notification chime.

export function playNotificationChime() {
  try {
    const ctx = new (window.AudioContext || window.webkitAudioContext)();
    const now = ctx.currentTime;
    const notes = [587.33, 880.0]; // D5 -> A5 warm academic chime
    notes.forEach((freq, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, now + i * 0.14);
      gain.gain.setValueAtTime(0.0001, now + i * 0.14);
      gain.gain.exponentialRampToValueAtTime(0.11, now + i * 0.14 + 0.03);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + i * 0.14 + 0.45);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + i * 0.14);
      osc.stop(now + i * 0.14 + 0.5);
    });
  } catch {
    // autoplay policy blocked before gesture
  }
}

export class AmbientFocusAudio {
  constructor() {
    this.ctx = null;
    this.source = null;
    this.gain = null;
    this.mode = 'off';
  }

  start(mode = 'brown') {
    this.stop();
    if (mode === 'off') return;
    try {
      const ctx = new (window.AudioContext || window.webkitAudioContext)();
      const bufferSize = ctx.sampleRate * 3;
      const buffer = ctx.createBuffer(1, bufferSize, ctx.sampleRate);
      const data = buffer.getChannelData(0);

      if (mode === 'brown') {
        let lastOut = 0.0;
        for (let i = 0; i < bufferSize; i++) {
          const white = Math.random() * 2 - 1;
          data[i] = (lastOut + 0.02 * white) / 1.02;
          lastOut = data[i];
          data[i] *= 2.4;
        }
      } else {
        // Soft rain pink-ish noise
        let b0 = 0, b1 = 0, b2 = 0;
        for (let i = 0; i < bufferSize; i++) {
          const white = Math.random() * 2 - 1;
          b0 = 0.997 * b0 + white * 0.029;
          b1 = 0.985 * b1 + white * 0.032;
          b2 = 0.950 * b2 + white * 0.048;
          data[i] = (b0 + b1 + b2 + white * 0.02) * 0.45;
        }
      }

      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.loop = true;

      const filter = ctx.createBiquadFilter();
      filter.type = 'lowpass';
      filter.frequency.value = mode === 'brown' ? 420 : 1200;

      const gain = ctx.createGain();
      gain.gain.value = 0.14;

      source.connect(filter);
      filter.connect(gain);
      gain.connect(ctx.destination);
      source.start();

      this.ctx = ctx;
      this.source = source;
      this.gain = gain;
      this.mode = mode;
    } catch {
      this.mode = 'off';
    }
  }

  stop() {
    try { this.source?.stop(); } catch {}
    try { this.ctx?.close(); } catch {}
    this.ctx = null;
    this.source = null;
    this.gain = null;
    this.mode = 'off';
  }
}

export class VoiceRecorderController {
  constructor({ canvas, onTranscript, onStatus, onComplete, lang = 'es-CO' }) {
    this.canvas = canvas;
    this.onTranscript = onTranscript;
    this.onStatus = onStatus;
    this.onComplete = onComplete;
    this.lang = lang;

    this.recording = false;
    this.recognition = null;
    this.mediaRecorder = null;
    this.stream = null;
    this.audioCtx = null;
    this.analyser = null;
    this.rafId = null;
    this.chunks = [];
    this.finalTranscript = '';
  }

  static supportsSpeechRecognition() {
    return Boolean(window.SpeechRecognition || window.webkitSpeechRecognition);
  }

  async start() {
    if (this.recording) return;
    this.recording = true;
    this.chunks = [];
    this.finalTranscript = '';

    // 1. Microphone stream for real waveform + MediaRecorder audio capture
    try {
      this.stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      this.audioCtx = new (window.AudioContext || window.webkitAudioContext)();
      const src = this.audioCtx.createMediaStreamSource(this.stream);
      this.analyser = this.audioCtx.createAnalyser();
      this.analyser.fftSize = 128;
      src.connect(this.analyser);
      this.drawWaveform();

      if (typeof MediaRecorder !== 'undefined') {
        const mime = MediaRecorder.isTypeSupported('audio/webm') ? 'audio/webm' : '';
        this.mediaRecorder = mime
          ? new MediaRecorder(this.stream, { mimeType: mime })
          : new MediaRecorder(this.stream);
        this.mediaRecorder.ondataavailable = (e) => {
          if (e.data.size > 0) this.chunks.push(e.data);
        };
        this.mediaRecorder.start(250);
      }
    } catch {
      // Mic permission denied or unavailable; still allow speech API or fallback
      this.drawIdleWave();
    }

    // 2. Web Speech API live Spanish transcription
    const SpeechRec = window.SpeechRecognition || window.webkitSpeechRecognition;
    if (SpeechRec) {
      const rec = new SpeechRec();
      rec.lang = this.lang;
      rec.continuous = true;
      rec.interimResults = true;
      rec.onresult = (event) => {
        let interim = '';
        let finals = '';
        for (let i = 0; i < event.results.length; i++) {
          const text = event.results[i][0].transcript;
          if (event.results[i].isFinal) {
            finals += text + ' ';
          } else {
            interim += text;
          }
        }
        this.finalTranscript = (finals + interim).trim();
        this.onTranscript?.(this.finalTranscript, Boolean(interim));
      };
      rec.onerror = (ev) => {
        if (ev.error === 'not-allowed') {
          this.onStatus?.('Permiso de micrófono denegado. Puedes escribir o subir un archivo de audio.', 'error');
        }
      };
      try {
        rec.start();
        this.recognition = rec;
        this.onStatus?.('Escuchando en español… di día, materia y franja horaria.', 'recording');
      } catch {
        this.onStatus?.('Grabando audio… escribe o dicta tu evento abajo.', 'recording');
      }
    } else {
      this.onStatus?.(
        'Grabando audio. Este navegador no expone reconocimiento de voz integrado; al detener podrás escribir o ajustar la transcripción.',
        'recording'
      );
    }
  }

  async stop() {
    if (!this.recording) return;
    this.recording = false;

    if (this.rafId) cancelAnimationFrame(this.rafId);
    try { this.recognition?.stop(); } catch {}

    let blob = null;
    if (this.mediaRecorder && this.mediaRecorder.state !== 'inactive') {
      blob = await new Promise((resolve) => {
        this.mediaRecorder.onstop = () => {
          resolve(new Blob(this.chunks, { type: this.mediaRecorder.mimeType || 'audio/webm' }));
        };
        this.mediaRecorder.stop();
      });
    }

    this.stream?.getTracks().forEach((t) => t.stop());
    try { this.audioCtx?.close(); } catch {}
    this.drawIdleWave();

    this.onStatus?.('Grabación finalizada.', 'idle');
    this.onComplete?.({ blob, transcript: this.finalTranscript });
  }

  drawWaveform() {
    if (!this.canvas || !this.analyser) return;
    const ctx = this.canvas.getContext('2d');
    const data = new Uint8Array(this.analyser.frequencyBinCount);
    const draw = () => {
      if (!this.recording) return;
      this.rafId = requestAnimationFrame(draw);
      this.analyser.getByteFrequencyData(data);

      const w = this.canvas.width;
      const h = this.canvas.height;
      ctx.clearRect(0, 0, w, h);

      const bars = 36;
      const step = Math.max(1, Math.floor(data.length / bars));
      const barW = Math.max(3, (w - (bars - 1) * 4) / bars);
      ctx.fillStyle = '#C84B31';
      for (let i = 0; i < bars; i++) {
        const val = data[i * step] / 255;
        const barH = Math.max(6, val * (h - 14));
        const x = i * (barW + 4);
        const y = (h - barH) / 2;
        ctx.beginPath();
        ctx.roundRect(x, y, barW, barH, 3);
        ctx.fill();
      }
    };
    draw();
  }

  drawIdleWave() {
    if (!this.canvas) return;
    const ctx = this.canvas.getContext('2d');
    const w = this.canvas.width;
    const h = this.canvas.height;
    ctx.clearRect(0, 0, w, h);
    const bars = 36;
    const barW = Math.max(3, (w - (bars - 1) * 4) / bars);
    ctx.fillStyle = 'rgba(132, 126, 115, 0.35)';
    for (let i = 0; i < bars; i++) {
      const barH = 6 + Math.abs(Math.sin(i * 0.45)) * 12;
      const x = i * (barW + 4);
      const y = (h - barH) / 2;
      ctx.beginPath();
      ctx.roundRect(x, y, barW, barH, 3);
      ctx.fill();
    }
  }
}
