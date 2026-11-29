package io.github.fga_apple.host

import io.github.fate_grand_automata.scripts.enums.RefillResourceEnum
import io.github.fate_grand_automata.scripts.prefs.IPerServerConfigPrefs

sealed interface RefillDecision {
    val lines: List<String>

    data class Proceed(override val lines: List<String>) : RefillDecision
    data class Refuse(override val lines: List<String>) : RefillDecision
}

object RefillGuard {
    fun decide(server: IPerServerConfigPrefs, allowRefill: Boolean): RefillDecision {
        val resources = server.resources
        if (resources.isEmpty()) return RefillDecision.Proceed(emptyList())
        if (resources != listOf(RefillResourceEnum.Copper)) {
            return RefillDecision.Refuse(
                listOf("AP 회복 자원이 구리 사과만이 아닙니다: $resources. 실제 계정에서는 구리 사과만 쓸 수 있어 시작하지 않습니다.")
            )
        }
        if (!allowRefill) {
            return RefillDecision.Refuse(
                listOf("설정에 AP 회복 아이템 사용이 켜져 있습니다. 의도한 것이면 --allow-refill 을 붙이세요.")
            )
        }
        if (server.selectedApple != RefillResourceEnum.Copper) {
            return RefillDecision.Refuse(
                listOf("AP 회복 자원은 구리 사과인데 선택된 사과가 ${server.selectedApple} 입니다. 구리 사과를 선택하세요.")
            )
        }
        val limit = if (server.shouldLimitRuns) "${server.limitRuns}회" else "없음"
        return RefillDecision.Proceed(
            listOf("구리 사과 최대 사용량: ${server.copperApple}개 (읽은 보유량), 실행 횟수 제한: $limit")
        )
    }
}
