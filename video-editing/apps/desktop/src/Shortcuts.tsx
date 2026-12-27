import { useId } from "react"

// Original monochrome die-cuts for the four entry points. The outer stroke is
// the paper rim, with a smaller ink stroke inside it.
export function Artwork({ index }: { index: number }) {
  const id = useId()
  const enamel = "url(#" + id + ")"
  const edge = "#fff"
  const ink = "#191919"
  const outline = [
    "M9 27 7 19Q6 15 11 14L56 4Q61 3 62 8L64 15 18 25H60Q64 25 64 30V55Q64 61 58 61H15Q9 61 9 55Z",
    "M9 22V12Q9 8 14 8H47Q52 8 52 13V16L59 14Q63 13 64 18L69 50Q70 55 65 56L24 63Q19 64 18 59L17 54H14Q9 54 9 49Z",
    "M12 53 10 14Q10 10 14 10H26Q30 10 30 14V29L44 9Q46 6 50 8L60 16Q63 18 61 21L47 39H62Q66 39 66 43V55Q66 60 61 60H20Q12 60 12 53Z",
    "M6 19Q6 13 12 13H26Q29 13 32 17L35 20H57Q63 20 63 26V29Q69 29 68 35L64 54Q63 59 57 59H13Q7 59 7 53Z",
  ][index]
  return (
    <svg
      viewBox="0 0 76 68"
      fill="none"
      strokeLinejoin="round"
      strokeLinecap="round"
      aria-hidden
    >
      <defs>
        <linearGradient id={id} x2="0" y2="1">
          <stop stopColor="#646464" />
          <stop offset="1" stopColor="#262626" />
        </linearGradient>
      </defs>
      <path d={outline} stroke={ink} strokeWidth="7" />
      <path d={outline} fill={enamel} stroke={edge} strokeWidth="4" />
      {index === 0 && (
        <g fill="white">
          <path d="m17 16 6-1 6 6-6 1zm15-3 6-1 6 6-6 1zm15-3 6-1 6 6-6 1z" />
          <path d="M11 34H62" stroke={edge} strokeWidth="1.6" />
          <path d="m32 39 12 7-12 7z" stroke={edge} strokeWidth="2" />
        </g>
      )}
      {index === 1 && (
        <g transform="rotate(-10 40 39)">
          <rect
            x="17"
            y="19"
            width="48"
            height="39"
            rx="4"
            fill="#fafafa"
            stroke={ink}
            strokeWidth="1.5"
          />
          <rect x="21" y="23" width="40" height="27" rx="2" fill={enamel} />
          <circle cx="49" cy="31" r="4" fill={edge} />
          <path d="m22 46 11-13 9 10 6-5 12 10H22Z" fill="#eee" />
        </g>
      )}
      {index === 2 && (
        <g>
          <path d="M33 41H63V57H26" fill="#909090" />
          <path
            d="m49 10 11 9-30 37-12-9z"
            fill="#eee"
            stroke={ink}
            strokeWidth="1.6"
          />
          <path d="m40 20 11 9-8 10-11-9z" fill="#aaa" />
          <path
            d="M12 12H28V51Q28 59 20 58Q14 58 14 51Z"
            fill={enamel}
            stroke={ink}
            strokeWidth="1.4"
          />
          <path d="M13 13H27V25H13Z" fill="#f9f9f9" />
          <path d="M14 26H27V37H14Z" fill="#aaa" />
          <circle cx="21" cy="51" r="3" fill={edge} />
        </g>
      )}
      {index === 3 && (
        <g>
          <path d="M12 42V25L57 24V38" fill="#fff" />
          <path
            d="M9 53 14 33Q15 29 20 29H63Q68 29 66 35L62 54Q61 57 56 57H13Q9 57 9 53Z"
            fill={enamel}
            stroke="#171717"
            strokeWidth="1.5"
          />
          <path d="M16 33Q17 31 20 31H61" stroke="#fff" strokeOpacity=".6" />
          <path d="M30 43H45" stroke="#fff" strokeWidth="3" />
        </g>
      )}
    </svg>
  )
}
