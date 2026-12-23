import { type ReactNode, useEffect, useRef, useState } from "react";

/**
 * A picture from the player's PC. It is drawn on a canvas, because the app's
 * security policy only lets images come from the app itself and from Modrinth.
 */
export function Picture(props: {
  load: () => Promise<ArrayBuffer>;
  /** Loads again when this changes. */
  of: string;
  label: string;
  /** Large pictures are made this wide, which saves a lot of memory. */
  width?: number;
  /** Shown when there is no picture. */
  children?: ReactNode;
}) {
  const { load, of, width } = props;
  const ref = useRef<HTMLCanvasElement>(null);
  const [missing, setMissing] = useState(false);
  const latest = useRef(load);
  latest.current = load;

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    let current = true;
    async function draw(canvas: HTMLCanvasElement) {
      const image = await createImageBitmap(
        new Blob([await latest.current()]),
        width ? { resizeWidth: width, resizeQuality: "high" } : {},
      );
      if (current) {
        canvas.width = image.width;
        canvas.height = image.height;
        canvas.getContext("2d")!.drawImage(image, 0, 0);
      }
      image.close();
    }
    // There can be hundreds of these, so each one waits until it is nearly in view.
    const watcher = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        watcher.disconnect();
        draw(canvas).catch(() => current && setMissing(true));
      },
      { rootMargin: "300px" },
    );
    watcher.observe(canvas);
    return () => {
      current = false;
      watcher.disconnect();
    };
  }, [of, width]);

  if (missing) return props.children;
  return <canvas ref={ref} role="img" aria-label={props.label || undefined} aria-hidden={!props.label} width={16} height={9} />;
}
