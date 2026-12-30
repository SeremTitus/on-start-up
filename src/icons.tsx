// Minimal stroke icons (Lucide-style), sized via the `icon`/`icon-sm` CSS
// classes. They inherit text color through currentColor.

interface IconProps {
  className?: string;
}

const base = {
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 2,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
  "aria-hidden": true,
};

export function ShieldIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z" />
    </svg>
  );
}

export function BackIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <path d="M19 12H5" />
      <path d="m12 19-7-7 7-7" />
    </svg>
  );
}

export function InfinityIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <path d="M12 12c-2-2.67-4-4-6-4a4 4 0 1 0 0 8c2 0 4-1.33 6-4Zm0 0c2 2.67 4 4 6 4a4 4 0 0 0 0-8c-2 0-4 1.33-6 4Z" />
    </svg>
  );
}

export function ChevronUpIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <path d="m18 15-6-6-6 6" />
    </svg>
  );
}

export function ChevronDownIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <path d="m6 9 6 6 6-6" />
    </svg>
  );
}

export function ArrowUpRightIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <path d="M7 17 17 7" />
      <path d="M7 7h10v10" />
    </svg>
  );
}

export function DuplicateIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <rect x="9" y="9" width="13" height="13" rx="2" ry="2" />
      <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
    </svg>
  );
}

export function PencilIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" />
      <path d="M18.5 2.5a2.1 2.1 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" />
    </svg>
  );
}

export function TerminalIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <polyline points="4 17 10 11 4 5" />
      <line x1="12" x2="20" y1="19" y2="19" />
    </svg>
  );
}

export function CopyIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <rect width="14" height="14" x="8" y="8" rx="2" ry="2" />
      <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />
    </svg>
  );
}

export function SlidersIcon({ className }: IconProps) {
  return (
    <svg {...base} className={className}>
      <line x1="21" x2="14" y1="4" y2="4" />
      <line x1="10" x2="3" y1="4" y2="4" />
      <line x1="21" x2="12" y1="12" y2="12" />
      <line x1="8" x2="3" y1="12" y2="12" />
      <line x1="21" x2="16" y1="20" y2="20" />
      <line x1="12" x2="3" y1="20" y2="20" />
      <line x1="14" x2="14" y1="2" y2="6" />
      <line x1="8" x2="8" y1="10" y2="14" />
      <line x1="16" x2="16" y1="18" y2="22" />
    </svg>
  );
}


export function TerminalBrandIcon({ id, className }: { id: string; className?: string }) {
  const size = { width: 16, height: 16, viewBox: "0 0 24 24", className, "aria-hidden": true as const };
  switch (id) {
    case "cmd":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#0c0c0c" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#8a8a8a" strokeWidth="1" />
          <path d="M4 7.5h3.5l-2 2 2 2H4" fill="none" stroke="#cccccc" strokeWidth="1.1" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M9 11.5h3" fill="none" stroke="#cccccc" strokeWidth="1.1" strokeLinecap="round" />
          <path d="m5 15 2.5-2.5L5 10" fill="none" stroke="#ffffff" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M9.5 16.5H14" fill="none" stroke="#ffffff" strokeWidth="1.6" strokeLinecap="round" />
        </svg>
      );
    case "powershell":
      return (
        <svg {...size}>
          <defs>
            <linearGradient id="psg1" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#5391FE" />
              <stop offset="100%" stopColor="#1B4F9C" />
            </linearGradient>
          </defs>
          <path d="M3.2 5.5c.2-1 1.1-1.8 2.2-1.8h15.1c1.1 0 1.8.8 1.6 1.8l-2.3 13c-.2 1-1.1 1.8-2.2 1.8H2.5c-1.1 0-1.8-.8-1.6-1.8l2.3-13Z" fill="url(#psg1)" />
          <path d="M3.2 5.5c.2-1 1.1-1.8 2.2-1.8h15.1c1.1 0 1.8.8 1.6 1.8l-2.3 13c-.2 1-1.1 1.8-2.2 1.8H2.5c-1.1 0-1.8-.8-1.6-1.8l2.3-13Z" fill="none" stroke="#7EB6FF" strokeWidth="0.8" />
          <path d="m7 9 4 3-5 3" fill="none" stroke="#FFFFFF" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M12.5 16h4.5" fill="none" stroke="#FFFFFF" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      );
    case "pwsh":
      return (
        <svg {...size}>
          <defs>
            <linearGradient id="psg2" x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#2D2D2D" />
              <stop offset="100%" stopColor="#111111" />
            </linearGradient>
          </defs>
          <path d="M3.2 5.5c.2-1 1.1-1.8 2.2-1.8h15.1c1.1 0 1.8.8 1.6 1.8l-2.3 13c-.2 1-1.1 1.8-2.2 1.8H2.5c-1.1 0-1.8-.8-1.6-1.8l2.3-13Z" fill="url(#psg2)" />
          <path d="M3.2 5.5c.2-1 1.1-1.8 2.2-1.8h15.1c1.1 0 1.8.8 1.6 1.8l-2.3 13c-.2 1-1.1 1.8-2.2 1.8H2.5c-1.1 0-1.8-.8-1.6-1.8l2.3-13Z" fill="none" stroke="#6C7BD9" strokeWidth="0.9" />
          <path d="m7 9 4 3-5 3" fill="none" stroke="#7DB7FF" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M12.5 16h4.5" fill="none" stroke="#C7B8FF" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      );
    case "git-bash":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#1f1b18" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#F05033" strokeWidth="1" />
          <path d="M12.2 6.2a1 1 0 0 1 1.4 0l1 1a1 1 0 0 1 0 1.4l-.8.8-1.6-1.6.0 0 .0 0ZM11 9l1.1 1.1c.2-.1.5-.2.8-.2.9 0 1.7.8 1.7 1.7 0 .3-.1.6-.2.8l1.2 1.2a1 1 0 0 1 0 1.4l-.1.1a1 1 0 0 1-1.4 0l-1.2-1.2c-.2.1-.5.2-.8.2-.9 0-1.7-.8-1.7-1.7 0-.3.1-.6.2-.8L9.6 10.5 8.9 9.8 7.7 11a1 1 0 0 1-1.4 0l-1-1a1 1 0 0 1 0-1.4l2.1-2.1a1 1 0 0 1 1.4 0l1 1a1 1 0 0 1 .1 1.3L9 9Z" fill="#F05033" />
          <path d="M16.2 15.2h2.8" fill="none" stroke="#f7c4b8" strokeWidth="1.4" strokeLinecap="round" />
        </svg>
      );
    case "wsl":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#1a120d" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#E95420" strokeWidth="1" />
          <circle cx="10" cy="10.2" r="3.8" fill="#E95420" />
          <circle cx="8.8" cy="9.2" r="0.45" fill="#fff" />
          <circle cx="11.2" cy="9.2" r="0.45" fill="#fff" />
          <path d="M8.4 11.2c.5.5 1 .8 1.6.8s1.1-.3 1.6-.8" fill="none" stroke="#fff" strokeWidth="0.8" strokeLinecap="round" />
          <path d="m14.2 14 1.6 1.6 2.4-2.8" fill="none" stroke="#ffffff" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );
    case "bash":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#2E3436" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#4E9A06" strokeWidth="1" />
          <path d="M5.2 9.2 8.2 12l-3 2.8" fill="none" stroke="#89e051" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M9.5 15.8h4.8" fill="none" stroke="#ffffff" strokeWidth="1.8" strokeLinecap="round" />
          <text x="12.2" y="11.2" fontSize="5.5" fontWeight="700" fill="#89e051" fontFamily="monospace">$</text>
        </svg>
      );
    case "zsh":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#1f2a1a" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#A6E22E" strokeWidth="1" />
          <text x="4.5" y="13" fontSize="7" fontWeight="700" fill="#A6E22E" fontFamily="monospace">%</text>
          <path d="M11.5 16h5" fill="none" stroke="#d6f5a3" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      );
    case "fish":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#2b1e10" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#E67E22" strokeWidth="1" />
          <path d="M5.5 12.2c1.5-2.6 3.9-4 7-4 2.4 0 4.4.8 6 2.5l-1.8 1.5 1.8 1.5c-1.6 1.7-3.6 2.5-6 2.5-3.1 0-5.5-1.4-7-4Z" fill="#E67E22" />
          <path d="M7.2 12.2c1.1-1.7 2.9-2.6 5.3-2.6 1.6 0 3 .4 4.2 1.3" fill="none" stroke="#F8CFA3" strokeWidth="0.8" strokeLinecap="round" />
          <circle cx="15.2" cy="11.2" r="0.8" fill="#2b1e10" />
          <circle cx="15.4" cy="11" r="0.3" fill="#fff" />
        </svg>
      );
    case "nu":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#1a2e1f" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#4E9A06" strokeWidth="1" />
          <path d="M6 8.5 10.5 16" fill="none" stroke="#4ADE80" strokeWidth="2" strokeLinecap="round" />
          <path d="M10.5 8.5 6 16" fill="none" stroke="#16A34A" strokeWidth="2" strokeLinecap="round" />
          <path d="M13 9v7" fill="none" stroke="#86EFAC" strokeWidth="1.8" strokeLinecap="round" />
          <path d="M13 9c1.8 0 3 1 3 2.4V16" fill="none" stroke="#86EFAC" strokeWidth="1.8" strokeLinecap="round" />
        </svg>
      );
    case "sh":
    case "dash":
    case "ksh":
    case "tcsh":
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#1e1e1e" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#9ca3af" strokeWidth="1" />
          <path d="m5.5 10 2.5 2.5-2.5 2.5" fill="none" stroke="#d4d4d4" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M10 16h4.5" fill="none" stroke="#d4d4d4" strokeWidth="1.7" strokeLinecap="round" />
        </svg>
      );
    default:
      return (
        <svg {...size}>
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="#1f2937" />
          <rect x="1.5" y="3.5" width="21" height="17" rx="2.5" fill="none" stroke="#6b7280" strokeWidth="1" />
          <path d="m6 10 2.5 2.5L6 15" fill="none" stroke="#d1d5db" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
          <path d="M10.5 16H15" fill="none" stroke="#d1d5db" strokeWidth="1.7" strokeLinecap="round" />
        </svg>
      );
  }
}
