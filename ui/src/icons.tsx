import type { SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement> & { size?: number };

function iconProps({ size = 24, ...rest }: IconProps) {
  return {
    width: size,
    height: size,
    viewBox: "0 0 24 24",
    fill: "currentColor",
    "aria-hidden": true,
    ...rest,
  } as SVGProps<SVGSVGElement>;
}

export function IconHome(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <path d="M12 3l9.5 8.5h-3V21h-5.5v-6h-2v6H5.5v-9.5h-3z" />
    </svg>
  );
}

export function IconPlay(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <circle cx="12" cy="6.5" r="3.5" />
      <path d="M8.5 19l1.8-9h3.4l1.8 9z" />
      <rect x="6.5" y="19" width="11" height="3" rx="1.2" />
    </svg>
  );
}

export function IconPuzzle(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <path d="M9 3h4a1 1 0 0 1 1 1v3h3a1 1 0 0 1 1 1v3h-1.5a2 2 0 1 0 0 4H18v4a1 1 0 0 1-1 1h-4v-1.5a2 2 0 1 0-4 0V20H5a1 1 0 0 1-1-1v-4h1.5a2 2 0 1 0 0-4H4V8a1 1 0 0 1 1-1h3V4a1 1 0 0 1 1-1z" />
    </svg>
  );
}

export function IconLearn(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <path d="M12 4L1 9l11 5 9-4.1V17h2V9z" />
      <path d="M5 13v4c0 1.6 3 3 7 3s7-1.4 7-3v-4l-7 3.2z" />
    </svg>
  );
}

export function IconMore(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <circle cx="5" cy="12" r="2" />
      <circle cx="12" cy="12" r="2" />
      <circle cx="19" cy="12" r="2" />
    </svg>
  );
}

export function IconSearch(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <circle cx="10.5" cy="10.5" r="6.5" stroke="currentColor" strokeWidth="2.2" />
      <path d="M20 20l-5-5" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
    </svg>
  );
}

export function IconBell(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <path d="M12 3a6 6 0 0 0-6 6v4l-2 3v1h16v-1l-2-3V9a6 6 0 0 0-6-6zM9.5 19.5a2.5 2.5 0 0 0 5 0z" />
    </svg>
  );
}

export function IconUser(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <circle cx="12" cy="8" r="4.5" />
      <path d="M3.5 21c.8-4.5 4-7 8.5-7s7.7 2.5 8.5 7z" />
    </svg>
  );
}

export function IconClock(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="2.2" />
      <path d="M12 7v5l3 2" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
    </svg>
  );
}

export function IconBolt(props: IconProps) {
  return (
    <svg {...iconProps(props)}>
      <path d="M13 2L5 14h5l-1 8 8-12h-5z" />
    </svg>
  );
}

export function IconBack(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <path
        d="M15 5l-7 7 7 7"
        stroke="currentColor"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconFlip(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <path
        d="M7 4v13M7 17l-3-3M7 17l3-3M17 20V7M17 7l-3 3M17 7l3 3"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconUndo(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <path
        d="M9 4L3 10l6 6M3 10h9a7 7 0 0 1 0 14"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        transform="translate(0,-2)"
      />
    </svg>
  );
}

export function IconHint(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <path
        d="M12 3a6 6 0 0 0-3.5 10.9V17h7v-3.1A6 6 0 0 0 12 3zM9.5 20h5"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconDraw(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <path
        d="M5 12h14M9 7l-4 5 4 5M15 7l4 5-4 5"
        stroke="currentColor"
        strokeWidth="1.9"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconFlag(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <path
        d="M6 21V4M6 5h12l-3 4 3 4H6"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function IconChevron(props: IconProps) {
  return (
    <svg {...iconProps({ ...props, fill: "none" })}>
      <path
        d="M9 5l7 7-7 7"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function BrandMark({ size = 32 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden>
      <rect width="32" height="32" rx="9" fill="var(--accent)" />
      <path
        d="M8 24V10l4.5 3.5h7L24 10v14c0 2-2 4-4.5 4h-7C10 28 8 26 8 24z"
        fill="#111"
      />
      <ellipse cx="13" cy="19" rx="1.8" ry="2.2" fill="#fff" />
      <ellipse cx="19" cy="19" rx="1.8" ry="2.2" fill="#fff" />
    </svg>
  );
}
