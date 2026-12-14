/*--------------------------------------------*/
/* Скрипт для смены темы                      */
/*--------------------------------------------*/

function yandexThemeUpdate() {
    const body = document.body;
    if (
        !body.classList.contains("ym-dark-theme") &&
        !body.classList.contains("ym-light-theme")
    ) {
        body.classList.add("ym-light-theme");
    } else if (body.classList.contains("ym-dark-theme")) {
        body.classList.replace("ym-dark-theme", "ym-light-theme");
    }
}

yandexThemeUpdate();

/*--------------------------------------------*/
/* Наблюдатель за изменениями темы            */
/*--------------------------------------------*/

const themeObserver = new MutationObserver(() => {
    yandexThemeUpdate();
});

themeObserver.observe(document.body, {
    attributes: true,
    attributeFilter: ["class"]
});

