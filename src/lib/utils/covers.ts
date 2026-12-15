export function thumbCover(url?: string | null, size: 100 | 200 = 100): string {
  if (!url) return '';
  if (url.includes('avatars.yandex.net')) {
    return url.replace(/\/(400x400|600x600|1000x1000)(?=[/?#]|$)/, `/${size}x${size}`);
  }
  if (url.includes('sndcdn.com')) {
    const target = size === 100 ? '-large' : '-t300x300';
    return url.replace(/-(t500x500|crop|t300x300)(?=\.[a-zA-Z0-9]+(?:$|\?))/, target);
  }
  return url;
}
