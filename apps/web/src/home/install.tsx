import { useEffect, useState } from "react"
import * as stylex from "@stylexjs/stylex"
import { CheckIcon } from "@phosphor-icons/react/dist/csr/Check"
import { CopyIcon } from "@phosphor-icons/react/dist/csr/Copy"
import { states } from "@/theme/states"
import { color, duration, ease, font, radius, shadow, space, text } from "@/theme/tokens.stylex"

const command = "cargo install leno-cli"

const typing = stylex.keyframes({ from: { width: 0 } })
const calm = "@media (prefers-reduced-motion: reduce)"

const styles = stylex.create({
  line: {
    display: "flex",
    alignItems: "center",
    boxSizing: "border-box",
    width: "fit-content",
    height: space.s9,
    marginBlockStart: space.s5,
    borderWidth: 0,
    borderRadius: radius.lg,
    paddingInline: space.s3,
    backgroundColor: { default: color.well, ":hover": color.secondary },
    boxShadow: { default: "none", ":focus-visible": shadow.ring },
    color: color.foreground,
    fontFamily: font.mono,
    fontSize: text.compact,
    letterSpacing: 0,
    textAlign: "start",
    whiteSpace: "nowrap",
    cursor: "pointer",
    outline: "none",
  },
  prompt: { marginInlineEnd: "1ch", color: color.mutedForeground, userSelect: "none" },
  // The width stays, so that the line does not grow while its text is typed.
  room: { width: `${command.length}ch` },
  command: { display: "block", overflow: "hidden", width: `${command.length}ch` },
  typed: {
    animationName: { default: typing, [calm]: "none" },
    animationDuration: "0.75s",
    animationTimingFunction: `steps(${command.length})`,
    animationDelay: "0.15s",
    animationFillMode: "backwards",
  },
  icons: {
    display: "grid",
    marginInlineStart: space.s3,
    fontSize: "1rem",
    color: { default: color.mutedForeground, [stylex.when.ancestor(":hover")]: color.foreground },
  },
  icon: {
    gridArea: "1 / 1",
    transitionProperty: "scale, opacity",
    transitionDuration: duration.fade,
    transitionTimingFunction: ease.spring,
  },
  gone: { scale: 0.5, opacity: 0 },
})

/** The command that installs Leno. A click anywhere on it copies it. With `typed` it is written out first. */
export function Install({ typed, xstyle }: { typed: boolean; xstyle?: stylex.StyleXStyles }) {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timeout = setTimeout(() => setCopied(false), 1600)
    return () => clearTimeout(timeout)
  }, [copied])

  return (
    <>
      <button
        type="button"
        data-part="install"
        aria-label={`Copy “${command}”`}
        onClick={() => void navigator.clipboard.writeText(command).then(() => setCopied(true))}
        {...stylex.props(stylex.defaultMarker(), styles.line, xstyle)}
      >
        <span aria-hidden="true" {...stylex.props(styles.prompt)}>
          $
        </span>
        <span {...stylex.props(styles.room)}>
          <span {...stylex.props(styles.command, typed && styles.typed)}>{command}</span>
        </span>
        <span {...stylex.props(styles.icons)}>
          <CopyIcon aria-hidden="true" {...stylex.props(styles.icon, copied && styles.gone)} />
          <CheckIcon aria-hidden="true" {...stylex.props(styles.icon, !copied && styles.gone)} />
        </span>
      </button>
      <output {...stylex.props(states.srOnly)}>{copied ? "Copied" : ""}</output>
    </>
  )
}
