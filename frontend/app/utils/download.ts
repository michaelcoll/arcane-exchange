import { localIsoDate } from './local-date';

/** `arcane-exchange-collection-YYYY-MM-DD.csv`, dated with the local day of `date`. */
export const collectionExportFileName = (date: Date): string =>
  `arcane-exchange-collection-${localIsoDate(date)}.csv`;

/** Offers `content` to the browser as a CSV download named `fileName`. */
export const downloadCsv = (fileName: string, content: string) => {
  const url = URL.createObjectURL(new Blob([content], { type: 'text/csv;charset=utf-8' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(url);
};
