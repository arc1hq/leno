/** An icon that the build put into the page. */
export function Icon({ paths, className }: { paths: string; className?: string }) {
  return (
    <svg
      viewBox="0 0 256 256"
      aria-hidden="true"
      className={className}
      dangerouslySetInnerHTML={{ __html: paths }}
    />
  )
}
