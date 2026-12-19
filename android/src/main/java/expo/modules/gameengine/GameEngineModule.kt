package expo.modules.gameengine

import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

/** The engine's native library (jniLibs/<abi>/libgame_engine.so, from scripts/build-android.sh). */
object GameEngineNative {
  init {
    System.loadLibrary("game_engine")
  }

  /** One call: a JSON request in, a JSON answer out (the engine's CONTRACT.md). */
  external fun call(request: String): String
}

/** The engine for the app's JavaScript (js/call.native.ts): `GameEngine.call`, synchronous. */
class GameEngineModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("GameEngine")

    Function("call") { request: String ->
      GameEngineNative.call(request)
    }
  }
}
