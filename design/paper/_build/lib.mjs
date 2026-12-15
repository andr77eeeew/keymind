// Shared builders for the Paper & Airbrush screens. Everything but page() comes from the Relief build,
// because the markup is the same: this direction changes the stylesheet, the tokens and, screen by
// screen, the layout. page() adds the figure scripts.
import { page as reliefPage } from '../../_build/lib.mjs';

export * from '../../_build/lib.mjs';

const FIGURE = '<script src="assets/paper-airbrush.js"></script>\n<script src="assets/figure.js"></script>\n';

// figure: true when the body holds a <canvas class="paper" data-figure ...>.
export function page({ figure = false, ...options }) {
  const html = reliefPage(options);
  return figure ? html.replace('<script src="assets/review.js"></script>\n', `<script src="assets/review.js"></script>\n${FIGURE}`) : html;
}
