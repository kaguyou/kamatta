package jp.kamatta.app.ui

// sd10 絞り込み画面(カレッジ・学科・学年で絞り込み、該当件数をリアルタイム表示。クラス欄は仕様により置かない)。
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Scaffold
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
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.ic_close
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

    Scaffold(
        containerColor = KamattaColors.White,
        topBar = {
            // bottom_sheet_filter.xml の頭(取っ手・「絞り込み」18sp・リセット)。閉じる ✕ は全画面で出す間の代わり
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(KamattaColors.White)
                    .padding(horizontal = 16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                SheetHandle()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(top = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TopBarIconButton(
                        icon = Res.drawable.ic_close,
                        contentDescription = "閉じる",
                        onClick = onClose,
                        style = TopBarButtonStyle.Plain,
                        modifier = Modifier.padding(end = 4.dp),
                    )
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
            }
        },
        bottomBar = {
            Box(
                modifier = Modifier
                    .background(KamattaColors.White)
                    .padding(start = 16.dp, top = 20.dp, end = 16.dp, bottom = 28.dp),
            ) {
                val countText = when {
                    ui.isLoadingCount -> "件数を集計中..."
                    ui.matchingCount != null -> "${ui.matchingCount}件の${ui.itemLabel}を表示"
                    else -> "この条件で表示"
                }
                KamattaButton(
                    text = countText,
                    onClick = { onApply(ui.toPostFilter()) },
                    size = KamattaButtonSize.Sheet,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (ui.errorMessage != null) {
                ErrorBanner(message = ui.errorMessage.orEmpty(), modifier = Modifier.padding(top = 16.dp))
            }

            if (ui.isLoadingOptions) {
                LoadingBox()
            } else {
                // カレッジ
                Column(modifier = Modifier.padding(top = 16.dp)) {
                    FilterSectionLabel("カレッジ")
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OptionChip(
                            label = "すべて",
                            selected = ui.selectedCollege == null,
                            onClick = { scope.launch { presenter.selectCollege(null) } },
                        )
                        ui.colleges.forEach { college ->
                            OptionChip(
                                label = college,
                                selected = ui.selectedCollege == college,
                                onClick = { scope.launch { presenter.selectCollege(college) } },
                            )
                        }
                    }
                }

                // 学科(右に選んだカレッジ名)
                Column {
                    Row {
                        FilterSectionLabel("学科", Modifier.weight(1f))
                        ui.selectedCollege?.let { FilterSectionLabel(it, bold = false) }
                    }
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OptionChip(
                            label = "すべて",
                            selected = ui.selectedDepartmentId == null,
                            onClick = { scope.launch { presenter.selectDepartment(null) } },
                        )
                        ui.visibleDepartments.forEach { dept ->
                            OptionChip(
                                label = dept.departmentName,
                                selected = ui.selectedDepartmentId == dept.departmentId,
                                onClick = { scope.launch { presenter.selectDepartment(dept.departmentId) } },
                            )
                        }
                    }
                }

                // 学年(灰色の地の切り替え。クラス欄は product-specs/アカウントと設定.md により置かない)
                Column {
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
