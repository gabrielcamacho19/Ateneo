// Animated SVG Lofi Study Companions, Equipable Accessories, Avatar Frames & Cozy Scenes

export const PET_META = {
  gato: { name: 'Mochi el Gatito', emoji: '🐱', accent: '#E15B44', role: 'Ronroneo Lofi' },
  plantita: { name: 'Brote Mágico', emoji: '🪴', accent: '#2A8C6B', role: 'Energía Botánica' },
  buho: { name: 'Sabio el Búho', emoji: '🦉', accent: '#7C3AED', role: 'Guía de Parciales' },
  zorro: { name: 'Canela el Zorrito', emoji: '🦊', accent: '#D97706', role: 'Fan del Café' },
  capybara: { name: 'Chiguiro Zen', emoji: '🦫', accent: '#A16207', role: 'Cero Estrés' },
};

export const SCENE_META = {
  sunset_window: {
    name: 'Ventana al Atardecer',
    bg: 'linear-gradient(180deg, #3B1D5E 0%, #9D4EDD 34%, #F28482 68%, #F6BD60 100%)',
    windowTint: 'rgba(255, 180, 120, 0.25)',
    mood: 'sunset',
  },
  rainy_window: {
    name: 'Ventana con Lluvia',
    bg: 'linear-gradient(180deg, #1F2937 0%, #374151 42%, #6D597A 82%, #B56576 100%)',
    windowTint: 'rgba(147, 197, 253, 0.22)',
    mood: 'rain',
  },
  night_cafe: {
    name: 'Cafetería Nocturna',
    bg: 'linear-gradient(180deg, #1B1420 0%, #3B2322 45%, #7C3F2C 85%, #D97706 100%)',
    windowTint: 'rgba(251, 191, 36, 0.22)',
    mood: 'cafe',
  },
  old_library: {
    name: 'Librería Antigua',
    bg: 'linear-gradient(180deg, #1F2421 0%, #2D3A3A 46%, #5B4636 86%, #B08968 100%)',
    windowTint: 'rgba(52, 211, 153, 0.18)',
    mood: 'library',
  },
  balcony_dusk: {
    name: 'Balcón Dorado',
    bg: 'linear-gradient(180deg, #1E1B4B 0%, #4C1D95 40%, #BE185D 75%, #FB923C 100%)',
    windowTint: 'rgba(244, 114, 182, 0.20)',
    mood: 'stars',
  },
};

export function avatarFrameClass(frameId) {
  if (!frameId || frameId === 'none') return '';
  return `avatar-frame frame-${frameId}`;
}

export function getPetEmoji(petId) {
  return PET_META[petId]?.emoji || '🐱';
}

export function getPetSpeech(mood = 'idle', streakDays = 0, name = '') {
  const hi = name ? `${name}, ` : '';
  if (mood === 'studying') {
    const lines = [
      `${hi}estoy estudiando contigo. ¡Un minuto a la vez!`,
      'Música Lofi puesta y cero distracciones. Vas increíble.',
      'Respira hondo, este tema ya casi es tuyo.',
      'Cada Pomodoro suma granos de café y sube tu nivel.',
    ];
    return lines[Math.floor(Date.now() / 15000) % lines.length];
  }
  if (mood === 'sleeping') {
    return 'Zzz… aprovecha estos 5 minutos para estirarte o jugar en el Arcade.';
  }
  if (mood === 'cheering' || mood === 'happy') {
    return `¡SÍ! Así se hace${name ? `, ${name}` : ''}. ¡Se merece un cafecito! ✨`;
  }
  if (streakDays >= 7) {
    return `¡${streakDays} días de racha seguidos! Eres imparable 🔥`;
  }
  if (streakDays >= 1) {
    return `Llevas ${streakDays} día${streakDays === 1 ? '' : 's'} de racha. ¿Un Pomodoro o un reto en el Arcade?`;
  }
  return '¡Enciende tu racha hoy con 1 Pomodoro, 1 tarea o la Palabra del Campus!';
}

function renderAccessorySvg(accessory) {
  switch (accessory) {
    case 'headphones':
      return `
        <path d="M27 56 C27 25, 93 25, 93 56" fill="none" stroke="#4A3228" stroke-width="5.5" stroke-linecap="round"/>
        <rect x="20" y="50" width="11" height="20" rx="5" fill="#E15B44" stroke="#4A3228" stroke-width="2"/>
        <rect x="89" y="50" width="11" height="20" rx="5" fill="#E15B44" stroke="#4A3228" stroke-width="2"/>
      `;
    case 'glasses':
      return `
        <g stroke="#3B2A23" stroke-width="2.6" fill="rgba(255,253,248,0.45)">
          <circle cx="47" cy="60" r="9.5"/>
          <circle cx="73" cy="60" r="9.5"/>
          <line x1="56.5" y1="60" x2="63.5" y2="60"/>
        </g>
      `;
    case 'beanie':
      return `
        <path d="M32 42 C34 22, 86 22, 88 42 Z" fill="#E15B44" stroke="#4A3228" stroke-width="2"/>
        <rect x="30" y="38" width="60" height="9" rx="4.5" fill="#F59E0B" stroke="#4A3228" stroke-width="1.8"/>
        <circle cx="60" cy="21" r="6" fill="#FFFDFA" stroke="#4A3228" stroke-width="1.8"/>
      `;
    case 'scarf':
      return `
        <rect x="35" y="79" width="50" height="10" rx="5" fill="#E15B44" stroke="#4A3228" stroke-width="1.8"/>
        <path d="M70 86 L78 104 L66 104 L63 86 Z" fill="#F59E0B" stroke="#4A3228" stroke-width="1.6"/>
      `;
    case 'coffee':
      return `
        <g transform="translate(82,74)">
          <rect x="0" y="6" width="20" height="18" rx="4" fill="#FFFDFA" stroke="#4A3228" stroke-width="2"/>
          <path d="M20 10 C26 10, 26 20, 20 20" fill="none" stroke="#4A3228" stroke-width="2"/>
          <path d="M6 2 Q8 -3 6 -6 M13 2 Q15 -3 13 -6" fill="none" stroke="#D97706" stroke-width="1.8" stroke-linecap="round" class="pet-steam"/>
        </g>
      `;
    case 'lamp':
      return `
        <g transform="translate(4,16)">
          <circle cx="16" cy="20" r="14" fill="rgba(251,191,36,0.32)"/>
          <path d="M8 22 L24 22 L20 10 L12 10 Z" fill="#F59E0B" stroke="#4A3228" stroke-width="1.8"/>
          <line x1="16" y1="22" x2="16" y2="40" stroke="#4A3228" stroke-width="2.4"/>
          <line x1="10" y1="40" x2="22" y2="40" stroke="#4A3228" stroke-width="2.4" stroke-linecap="round"/>
        </g>
      `;
    case 'crown':
      return `
        <path d="M40 36 L45 18 L54 29 L60 15 L66 29 L75 18 L80 36 Z" fill="#F59E0B" stroke="#78350F" stroke-width="2" stroke-linejoin="round"/>
        <circle cx="60" cy="27" r="2.6" fill="#EC4899"/>
      `;
    default:
      return '';
  }
}

function renderEyes(mood) {
  if (mood === 'sleeping') {
    return `
      <path d="M42 60 Q47 64 52 60" fill="none" stroke="#271E1B" stroke-width="2.6" stroke-linecap="round"/>
      <path d="M68 60 Q73 64 78 60" fill="none" stroke="#271E1B" stroke-width="2.6" stroke-linecap="round"/>
      <text x="88" y="34" font-size="11" font-weight="700" fill="#7C3AED" class="pet-zzz">zZ</text>
    `;
  }
  if (mood === 'happy' || mood === 'cheering') {
    return `
      <path d="M42 61 Q47 54 52 61" fill="none" stroke="#271E1B" stroke-width="2.8" stroke-linecap="round"/>
      <path d="M68 61 Q73 54 78 61" fill="none" stroke="#271E1B" stroke-width="2.8" stroke-linecap="round"/>
      <text x="90" y="30" font-size="13" class="pet-sparkle">✨</text>
    `;
  }
  return `
    <circle cx="47" cy="59" r="4.2" fill="#271E1B"/>
    <circle cx="73" cy="59" r="4.2" fill="#271E1B"/>
    <circle cx="48.5" cy="57.5" r="1.4" fill="#FFFFFF"/>
    <circle cx="74.5" cy="57.5" r="1.4" fill="#FFFFFF"/>
  `;
}

function renderPetBody(petId, mood) {
  const eyes = renderEyes(mood);
  const book =
    mood === 'studying'
      ? `<g transform="translate(36,84)">
           <path d="M0 12 L24 8 L48 12 L48 22 L24 18 L0 22 Z" fill="#FFFDFA" stroke="#4A3228" stroke-width="1.8"/>
           <line x1="24" y1="8" x2="24" y2="18" stroke="#E15B44" stroke-width="1.8"/>
         </g>`
      : '';

  switch (petId) {
    case 'buho':
      return `
        <ellipse cx="60" cy="68" rx="31" ry="32" fill="#8B6F9E" stroke="#3D2B4C" stroke-width="2.4"/>
        <ellipse cx="60" cy="78" rx="19" ry="18" fill="#F3E8DC"/>
        <polygon points="36,42 46,32 50,46" fill="#7C5D91" stroke="#3D2B4C" stroke-width="2"/>
        <polygon points="84,42 74,32 70,46" fill="#7C5D91" stroke="#3D2B4C" stroke-width="2"/>
        <circle cx="47" cy="59" r="11" fill="#FFFDFA"/>
        <circle cx="73" cy="59" r="11" fill="#FFFDFA"/>
        ${eyes}
        <polygon points="56,65 64,65 60,72" fill="#F59E0B" stroke="#78350F" stroke-width="1.5"/>
        ${book}
      `;
    case 'zorro':
      return `
        <polygon points="31,49 36,24 53,42" fill="#EA7A3F" stroke="#4A3228" stroke-width="2.2" stroke-linejoin="round"/>
        <polygon points="89,49 84,24 67,42" fill="#EA7A3F" stroke="#4A3228" stroke-width="2.2" stroke-linejoin="round"/>
        <polygon points="36,43 39,30 48,41" fill="#FDE6D4"/>
        <polygon points="84,43 81,30 72,41" fill="#FDE6D4"/>
        <ellipse cx="60" cy="66" rx="32" ry="28" fill="#EA7A3F" stroke="#4A3228" stroke-width="2.4"/>
        <path d="M30 68 Q45 86 60 80 Q75 86 90 68 Q84 92 60 94 Q36 92 30 68 Z" fill="#FFF7ED"/>
        ${eyes}
        <ellipse cx="60" cy="69" rx="4" ry="3" fill="#271E1B"/>
        <circle cx="39" cy="68" r="4" fill="rgba(225,91,68,0.28)"/>
        <circle cx="81" cy="68" r="4" fill="rgba(225,91,68,0.28)"/>
        ${book}
      `;
    case 'capybara':
      return `
        <circle cx="38" cy="43" r="7.5" fill="#A6754B" stroke="#4A3228" stroke-width="2.2"/>
        <circle cx="82" cy="43" r="7.5" fill="#A6754B" stroke="#4A3228" stroke-width="2.2"/>
        <rect x="27" y="40" width="66" height="54" rx="28" fill="#B68357" stroke="#4A3228" stroke-width="2.4"/>
        <ellipse cx="60" cy="70" rx="18" ry="12" fill="#9A683F"/>
        <!-- Little zen tangerine on head -->
        <circle cx="60" cy="34" r="7.5" fill="#F97316" stroke="#7C2D12" stroke-width="1.6"/>
        <ellipse cx="64" cy="27" rx="4" ry="2" fill="#2A8C6B"/>
        ${eyes}
        <path d="M55 71 Q60 75 65 71" fill="none" stroke="#271E1B" stroke-width="2.2" stroke-linecap="round"/>
        ${book}
      `;
    case 'plantita':
      return `
        <path d="M38 72 L44 98 L76 98 L82 72 Z" fill="#D97757" stroke="#4A3228" stroke-width="2.2" stroke-linejoin="round"/>
        <rect x="34" y="66" width="52" height="10" rx="4" fill="#E15B44" stroke="#4A3228" stroke-width="2"/>
        <ellipse cx="60" cy="54" rx="16" ry="20" fill="#2A8C6B" stroke="#1E4D3B" stroke-width="2.2"/>
        <ellipse cx="42" cy="58" rx="13" ry="10" transform="rotate(-24 42 58)" fill="#34A87E" stroke="#1E4D3B" stroke-width="2"/>
        <ellipse cx="78" cy="58" rx="13" ry="10" transform="rotate(24 78 58)" fill="#34A87E" stroke="#1E4D3B" stroke-width="2"/>
        <circle cx="60" cy="32" r="5.5" fill="#F59E0B" stroke="#78350F" stroke-width="1.6"/>
        <g transform="translate(0,22)">${eyes}</g>
        <path d="M55 88 Q60 92 65 88" fill="none" stroke="#271E1B" stroke-width="2" stroke-linecap="round"/>
        ${book}
      `;
    case 'gato':
    default:
      return `
        <polygon points="32,51 35,26 52,42" fill="#F3D5B5" stroke="#4A3228" stroke-width="2.2" stroke-linejoin="round"/>
        <polygon points="88,51 85,26 68,42" fill="#F3D5B5" stroke="#4A3228" stroke-width="2.2" stroke-linejoin="round"/>
        <polygon points="36,45 38,32 47,42" fill="#F2A399"/>
        <polygon points="84,45 82,32 73,42" fill="#F2A399"/>
        <ellipse cx="60" cy="66" rx="32" ry="28" fill="#F6DFC4" stroke="#4A3228" stroke-width="2.4"/>
        <!-- Soft tabby stripes -->
        <path d="M54 39 L56 46 M60 38 L60 47 M66 39 L64 46" stroke="#C89F78" stroke-width="2.4" stroke-linecap="round"/>
        ${eyes}
        <polygon points="57,66 63,66 60,69" fill="#E15B44"/>
        <path d="M54 71 Q57 74 60 70 Q63 74 66 71" fill="none" stroke="#4A3228" stroke-width="2" stroke-linecap="round"/>
        <circle cx="38" cy="66" r="4.2" fill="rgba(225,91,68,0.28)"/>
        <circle cx="82" cy="66" r="4.2" fill="rgba(225,91,68,0.28)"/>
        ${book}
      `;
  }
}

export function renderPetSvg(petId = 'gato', accessoryId = 'none', mood = 'idle', size = 92) {
  const safePet = PET_META[petId] ? petId : 'gato';
  return `
    <div class="lofi-pet-stage mood-${mood}" style="width:${size}px;height:${size}px">
      <svg viewBox="0 0 120 116" width="${size}" height="${size}" aria-label="${PET_META[safePet].name}">
        <ellipse cx="60" cy="105" rx="32" ry="6" fill="rgba(68,44,28,0.12)"/>
        ${renderPetBody(safePet, mood)}
        ${renderAccessorySvg(accessoryId)}
      </svg>
    </div>
  `;
}
