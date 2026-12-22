// ==UserScript==
// @name         Volna Direct Redirect
// @namespace    https://github.com/deloriantype/volna
// @version      0.2.15
// @description  Автоматически открывает ссылки Spotify, Яндекс Музыки и SoundCloud в приложении Volna через volna://
// @match        *://open.spotify.com/track/*
// @match        *://open.spotify.com/intl-*/track/*
// @match        *://open.spotify.com/artist/*
// @match        *://open.spotify.com/intl-*/artist/*
// @match        *://music.yandex.ru/track/*
// @match        *://music.yandex.ru/album/*/track/*
// @match        *://music.yandex.ru/album/*
// @match        *://music.yandex.ru/artist/*
// @match        *://soundcloud.com/*/*
// @run-at       document-start
// @grant        window.close
// ==/UserScript==

(function () {
  'use strict';
  const href = window.location.href;
  if (!href) return;
  const target = 'volna://open?url=' + encodeURIComponent(href);
  window.location.replace(target);
  setTimeout(() => {
    try { window.close(); } catch (_) {}
  }, 600);
})();
