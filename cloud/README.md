# Volna Cloud (Cloudflare Workers + D1 + Durable Objects + Telegram Bot)

Бэкенд для **Volna ID** (вход через Telegram-бота, Discord и Email), **Плейлистов сообщества** и **Volna Jam** (совместное прослушивание по WebSocket).

## Деплой за 4 шага

```bash
cd cloud
npm install
npx wrangler login
npx wrangler d1 create volna-cloud-db
```

1. Скопируй `database_id` из вывода `d1 create` в `wrangler.toml`.
2. Накати схему БД:
   ```bash
   npx wrangler d1 execute volna-cloud-db --remote --file=./schema.sql
   ```
3. Задай секреты:
   ```bash
   npx wrangler secret put JWT_SECRET
   npx wrangler secret put TELEGRAM_BOT_TOKEN
   npx wrangler secret put DISCORD_CLIENT_SECRET
   ```
   И пропиши `TELEGRAM_BOT_USERNAME` в `wrangler.toml` (из `@BotFather`).
4. Задеплой воркер и привяжи вебхук Telegram-бота:
   ```bash
   npx wrangler deploy
   curl "https://api.telegram.org/bot<TELEGRAM_BOT_TOKEN>/setWebhook?url=https://<ТВОЙ_WORKER>.workers.dev/webhook/telegram"
   ```
5. В клиенте Volna открой вкладку **Сообщество** → укажи URL воркера `https://<ТВОЙ_WORKER>.workers.dev`.
