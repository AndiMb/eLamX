// Which eLamX this is: the version, and the commit it was built from. The
// report and the raw data name the same two.
export const VERSION: string = import.meta.env.VITE_ELAMX_VERSION ?? "dev";
export const BUILD: string = import.meta.env.VITE_ELAMX_BUILD ?? "dev";
