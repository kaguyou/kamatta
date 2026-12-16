package jp.kamatta.app.data

import io.ktor.client.engine.HttpClientEngineFactory

/** OS ごとの Ktor エンジン(Android は OkHttp、iOS は Darwin)を返す。 */
expect fun httpClientEngineFactory(): HttpClientEngineFactory<*>
