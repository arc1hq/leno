import * as stylex from "@stylexjs/stylex"
import { Switch } from "@/components/ui/switch"
import {
  Select,
  SelectTrigger,
  SelectValue,
  SelectContent,
  SelectGroup,
  SelectItem,
} from "@/components/ui/select"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { type Choices, picks } from "@/previews/settings"
import { color, leading, line, space, text, width } from "@/theme/tokens.stylex"

const narrow = "@media (width < 420px)"
const styles = stylex.create({
  row: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    flexWrap: "wrap",
    columnGap: { default: space.s4, [narrow]: space.s1 },
    rowGap: space.s1_5,
    minHeight: "2.75rem",
    paddingBlock: space.s1,
    paddingInlineStart: { default: space.s4, [narrow]: space.s2_5 },
    paddingInlineEnd: "5px",
    borderBlockStartWidth: { default: line.hairline, ":first-child": 0 },
    borderBlockStartStyle: "solid",
    borderBlockStartColor: color.border,
    color: color.foreground,
    fontSize: text.sm,
    lineHeight: leading.sm,
  },
  switchTarget: { "::after": { insetInlineEnd: "-5px" } },
  choice: { marginInlineStart: "auto", maxWidth: "100%" },
  option: {
    fontSize: { default: text.sm, [narrow]: text.code },
    lineHeight: leading.sm,
    paddingInline: { default: space.s2_5, [narrow]: space.s1_5 },
  },
  select: { width: { default: width.narrow, [narrow]: "10rem" } },
})

const variants = ["primary", "outline", "secondary", "ghost", "danger", "link"].map((value) => ({
  value,
  label: value === "primary" ? "default" : value === "danger" ? "destructive" : value,
}))
const ids: Record<string, string> = { compact: "compact", sm: "compact", default: "regular" }

interface SegmentsProps {
  id: string
  label: string
  choices: string[]
  value: string
  change: (value: string) => void
}

function Segments({ id, label, choices, value, change }: SegmentsProps) {
  return (
    <div {...stylex.props(styles.row)}>
      <span>{label}</span>
      <ToggleGroup
        id={id}
        aria-label={label}
        spacing={0}
        size="sm"
        value={[value]}
        onValueChange={([next]) => next && change(next)}
        xstyle={styles.choice}
      >
        {choices.map((choice) => (
          <ToggleGroupItem
            key={choice}
            value={choice}
            id={id === "size" ? ids[choice] : undefined}
            data-value={choice}
            xstyle={styles.option}
          >
            {choice}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </div>
  )
}

interface ControlsProps {
  slug: string
  choices: Choices
  choose: (change: Partial<Choices>) => void
  dark: boolean
}

export function Controls({ slug, choices, choose, dark }: ControlsProps) {
  const segments = (key: keyof Choices, options: string[], id: string = key, label: string = key) => (
    <Segments
      id={id}
      label={label}
      choices={options}
      value={String(choices[key] ?? (dark ? "dark" : "light"))}
      change={(value) => choose({ [key]: value })}
    />
  )
  if (slug === "styling")
    return (
      <>
        {segments("component", ["button", "input", "select"], "theme-component")}
        {segments("scheme", ["light", "dark"], "theme-scheme")}
        {segments("density", ["regular", "compact"], "theme-density")}
        {segments("radius", ["default", "0", "4", "12"], "theme-radius")}
      </>
    )
  const button = slug === "button"
  const switches: ("loading" | "loop" | "autoplay" | "disabled")[] = [
    ...(button ? (["loading"] as const) : []),
    ...(slug === "carousel" ? (["loop", "autoplay"] as const) : []),
    "disabled",
  ]
  return (
    <>
      {button && (
        <div {...stylex.props(styles.row)}>
          <span id="variant-label">variant</span>
          <Select
            items={variants}
            value={choices.variant}
            onValueChange={(variant) => variant && choose({ variant })}
          >
            <SelectTrigger id="variant" aria-labelledby="variant-label" xstyle={styles.select}>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                {variants.map(({ value, label }) => (
                  <SelectItem key={value} value={value}>
                    {label}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </div>
      )}
      {(slug === "tabs" || slug === "stepper") &&
        segments("orientation", ["horizontal", "vertical"], slug + "-orientation")}
      {slug === "tabs" && segments("tabs", ["pill", "line"], "tabs-variant", "variant")}
      {slug === "composer" && segments("enter", picks.enter)}
      {slug === "image-cropper" && segments("crop", picks.crop, "crop", "aspect")}
      {slug === "carousel" && segments("slides", picks.slides, "slides", "slides per view")}
      {segments("size", button ? ["default", "xs", "sm", "lg"] : ["default", "compact"])}
      {button && segments("icon", ["none", "start", "end"], "button-icon", "iconPosition")}
      {switches.map((key) => (
        <div {...stylex.props(styles.row)} key={key}>
          <label htmlFor={key}>{key}</label>
          <Switch
            xstyle={styles.switchTarget}
            id={key}
            aria-label={key}
            checked={choices[key]}
            onCheckedChange={(checked) => choose({ [key]: checked })}
          />
        </div>
      ))}
    </>
  )
}
