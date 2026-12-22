package jp.kamatta.app.ui

// sd10 絞り込み(カレッジ・学科・学年で絞り込み、該当件数をリアルタイム表示。クラス欄は仕様により置かない)。
// bottom_sheet_filter.xml のとおり、タイムライン・イベント一覧・検索の上に下から出るシートで重ねる(App.kt)。
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import jp.kamatta.app.data.PostFilter
import kotlinx.coroutines.launch

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FilterScreen(
    presenter: FilterPresenter,
    onClose: () -> Unit,
    onApply: (PostFilter) -> Unit,
    onSessionExpired: () -> Unit,
) {
    val ui by presenter.state.collectAsState()
    val scope = rememberCoroutineScope()

    LaunchedEffect(presenter) {
        presenter.load()
    }
    LaunchedEffect(ui.sessionExpired) {
        if (ui.sessionExpired) onSessionExpired()
    }

    // bottom_sheet_filter.xml: 下から出るシート(つまみ・「絞り込み」18sp・リセット → カレッジ・学科・学年 → 「N件の…を表示」)。
    // シートの外を押すか下へ払うと閉じる(onClose)。下の一覧は App が残したまま重ねる
    KamattaBottomSheet(onDismiss = onClose) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "絞り込み",
                fontSize = KamattaTextSize.T18,
                fontWeight = FontWeight.Bold,
                color = KamattaColors.TextPrimary,
                modifier = Modifier.weight(1f),
            )
            KamattaTextButton(
                text = "リセット",
                onClick = { scope.launch { presenter.reset() } },
            )
        }
        Column(
            // 中身が長いときはシートの中で巻き取る(確定ボタンは常に下に見せる)
            modifier = Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),
        ) {
            if (ui.errorMessage != null) {
                ErrorBanner(message = ui.errorMessage.orEmpty(), modifier = Modifier.padding(top = 16.dp))
            }

            if (ui.isLoadingOptions) {
                Box(Modifier.fillMaxWidth().heightIn(min = 160.dp)) { LoadingBox() }
            } else {
                // カレッジ
                Column(modifier = Modifier.padding(top = 16.dp)) {
                    FilterSectionLabel("カレッジ")
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OptionChip(
                            label = "すべて",
                            selected = ui.selectedCollege == null,
                            onClick = { scope.launch { presenter.selectCollege(null) } },
                            modifier = Modifier.padding(bottom = 8.dp),
                        )
                        ui.colleges.forEach { college ->
                            OptionChip(
                                label = college,
                                selected = ui.selectedCollege == college,
                                onClick = { scope.launch { presenter.selectCollege(college) } },
                                modifier = Modifier.padding(bottom = 8.dp),
                            )
                        }
                    }
                }

                // 学科(右に選んだカレッジ名)
                Column(modifier = Modifier.padding(top = 16.dp)) {
                    Row {
                        FilterSectionLabel("学科", Modifier.weight(1f))
                        ui.selectedCollege?.let { FilterSectionLabel(it, bold = false) }
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OptionChip(
                            label = "すべて",
                            selected = ui.selectedDepartmentId == null,
                            onClick = { scope.launch { presenter.selectDepartment(null) } },
                            modifier = Modifier.padding(bottom = 8.dp),
                        )
                        ui.visibleDepartments.forEach { dept ->
                            OptionChip(
                                label = dept.departmentName,
                                selected = ui.selectedDepartmentId == dept.departmentId,
                                onClick = { scope.launch { presenter.selectDepartment(dept.departmentId) } },
                                modifier = Modifier.padding(bottom = 8.dp),
                            )
                        }
                    }
                }

                // 学年(灰色の地の切り替え。クラス欄は product-specs/アカウントと設定.md により置かない)
                Column(modifier = Modifier.padding(top = 16.dp)) {
                    FilterSectionLabel("学年")
                    val gradeOptions = listOf<Int?>(null) + ui.grades
                    SegmentedTabs(
                        labels = gradeOptions.map { grade -> if (grade == null) "すべて" else "${grade}年" },
                        selectedIndex = gradeOptions.indexOf(ui.selectedGrade),
                        onSelect = { index -> scope.launch { presenter.selectGrade(gradeOptions[index]) } },
                    )
                }
            }
        }
        val countText = when {
            ui.isLoadingCount -> "件数を集計中..."
            ui.matchingCount != null -> "${ui.matchingCount}件の${ui.itemLabel}を表示"
            else -> "この条件で表示"
        }
        KamattaButton(
            text = countText,
            onClick = { onApply(ui.toPostFilter()) },
            size = KamattaButtonSize.Sheet,
            modifier = Modifier.fillMaxWidth().padding(top = 20.dp),
        )
    }
}

/** 欄の見出し(13sp text_secondary、下に 8dp)。 */
@Composable
private fun FilterSectionLabel(text: String, modifier: Modifier = Modifier, bold: Boolean = true) {
    Text(
        text = text,
        fontSize = KamattaTextSize.T13,
        fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal,
        color = KamattaColors.TextSecondary,
        modifier = modifier.padding(bottom = 8.dp),
    )
}
