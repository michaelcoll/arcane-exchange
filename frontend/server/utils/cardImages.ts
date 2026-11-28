import { stat } from 'node:fs/promises';
import { join } from 'node:path';

/**
 * Card images never change under a given URL: the URL exposed to clients is versioned by the
 * image source, so Cloudflare and browsers may keep them for a year.
 */
export const CARD_IMAGE_CACHE_CONTROL = 'public, max-age=31536000, immutable';

/**
 * `{SET}_{number}_{LANGUAGE}.webp`, suffixed `_back` for a back, as written by the backend
 * (`card_image_file_name`): the collector number is escaped to `[A-Za-z0-9~-]`, so a valid name
 * can never leave the folder.
 */
const CARD_IMAGE_FILE_NAME = /^[A-Za-z0-9]+_[A-Za-z0-9~-]+_[A-Z]{2}(_back)?\.webp$/;

export function isCardImageFileName(name: string): boolean {
  return CARD_IMAGE_FILE_NAME.test(name);
}

/**
 * `{uuid}.webp`, as written by the backend (`product_image_file_name`) in the same folder as the
 * card images: a Product reference image.
 */
const PRODUCT_IMAGE_FILE_NAME =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\.webp$/;

export function isProductImageFileName(name: string): boolean {
  return PRODUCT_IMAGE_FILE_NAME.test(name);
}

/** The stored image `name` in `dir`, or `null` when the card is still pending. */
export function findCardImage(
  dir: string | undefined,
  name: string,
): Promise<{ path: string; size: number } | null> {
  return findStoredImage(dir, name, isCardImageFileName);
}

/** The stored image `name` in `dir`, or `null` when the product has none yet. */
export function findProductImage(
  dir: string | undefined,
  name: string,
): Promise<{ path: string; size: number } | null> {
  return findStoredImage(dir, name, isProductImageFileName);
}

async function findStoredImage(
  dir: string | undefined,
  name: string,
  isValidName: (name: string) => boolean,
): Promise<{ path: string; size: number } | null> {
  if (!dir || !isValidName(name)) return null;
  const path = join(dir, name);
  try {
    const stats = await stat(path);
    return stats.isFile() ? { path, size: stats.size } : null;
  } catch {
    return null;
  }
}
