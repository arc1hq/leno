import {
  CodeBlockActions,
  CodeBlockHeader,
  CodeBlockPanel,
  CodeBlockRoot,
  CodeBlockTitle,
  CodeBlockViewport,
  Pre,
} from "@/components/ui/code-block"
import * as stylex from "@stylexjs/stylex"

const small = "@media (width < 48rem)"
const styles = stylex.create({
  caption: { display: { default: "none", [small]: "flex" } },
  floating: { display: { default: null, [small]: "none" } },
})

export function Highlighted({ html, label }: { html: string; label?: string }) {
  return (
    <Pre aria-label={label}>
      <code dangerouslySetInnerHTML={{ __html: html }} />
    </Pre>
  )
}

// Wide screens float the buttons over the code. Phones show them in a bar with the language.
export function Snippet({ html, label }: { html: string; label: string }) {
  return (
    <div className="snippet" data-label={label}>
      <CodeBlockRoot className="highlights">
        <CodeBlockHeader xstyle={styles.caption}>
          <CodeBlockTitle>{label}</CodeBlockTitle>
          <CodeBlockActions />
        </CodeBlockHeader>
        <CodeBlockPanel>
          <CodeBlockActions floating xstyle={styles.floating} />
          <CodeBlockViewport aria-label={label}>
            <Highlighted html={html} label={label} />
          </CodeBlockViewport>
        </CodeBlockPanel>
      </CodeBlockRoot>
    </div>
  )
}
