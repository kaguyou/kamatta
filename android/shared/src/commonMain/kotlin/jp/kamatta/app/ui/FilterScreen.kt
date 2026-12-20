package jp.kamatta.app.ui

// sd10 絞り込み画面(カレッジ・学科・学年で絞り込み、該当件数をリアルタイム表示。クラス欄は仕様により置かない)。
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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

    Scaffold(
        containerColor = KamattaColors.Surface,
        topBar = {
            Column(modifier = Modifier.background(KamattaColors.Surface)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    TextButton(onClick = onClose) {
                        Text("閉じる", color = KamattaColors.TextPrimary)
                    }
                    Text(
                        text = "絞り込み",
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextPrimary,
                    )
                    TextButton(onClick = { scope.launch { presenter.reset() } }) {
                        Text(
                            text = "リセット",
                            color = KamattaColors.OnPrimaryContainer,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }
                HorizontalDivider(color = KamattaColors.Border)
            }
        },
        bottomBar = {
            Surface(color = KamattaColors.Surface) {
                Column(modifier = Modifier.padding(16.dp)) {
                    val countText = when {
                        ui.isLoadingCount -> "件数を集計中..."
                        ui.matchingCount != null -> "${ui.matchingCount}件の${ui.itemLabel}を表示"
                        else -> "この条件で表示"
                    }
                    Button(
                        onClick = { onApply(ui.toPostFilter()) },
                        modifier = Modifier.fillMaxWidth().height(50.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = KamattaColors.Primary,
                            contentColor = KamattaColors.TextPrimary,
                        ),
                        shape = RoundedCornerShape(14.dp),
                    ) {
                        Text(countText, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(18.dp),
        ) {
            if (ui.errorMessage != null) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(10.dp),
                    color = KamattaColors.ErrorContainer,
                ) {
                    Text(
                        text = ui.errorMessage.orEmpty(),
                        fontSize = 12.sp,
                        color = KamattaColors.ErrorDark,
                        modifier = Modifier.padding(10.dp),
                    )
                }
            }

            if (ui.isLoadingOptions) {
                CircularProgressIndicator()
            } else {
                // カレッジ
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "カレッジ",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextSecondary,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FilterChipButton(
                            label = "すべて",
                            selected = ui.selectedCollege == null,
                            onClick = { scope.launch { presenter.selectCollege(null) } },
                        )
                        ui.colleges.forEach { college ->
                            FilterChipButton(
                                label = college,
                                selected = ui.selectedCollege == college,
                                onClick = { scope.launch { presenter.selectCollege(college) } },
                            )
                        }
                    }
                }

                // 学科
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "学科",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextSecondary,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FilterChipButton(
                            label = "すべて",
                            selected = ui.selectedDepartmentId == null,
                            onClick = { scope.launch { presenter.selectDepartment(null) } },
                        )
                        ui.visibleDepartments.forEach { dept ->
                            FilterChipButton(
                                label = dept.departmentName,
                                selected = ui.selectedDepartmentId == dept.departmentId,
                                onClick = { scope.launch { presenter.selectDepartment(dept.departmentId) } },
                            )
                        }
                    }
                }

                // 学年(クラス欄は product-specs/アカウントと設定.md により置かない)
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = "学年",
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Bold,
                        color = KamattaColors.TextSecondary,
                    )
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        FilterChipButton(
                            label = "すべて",
                            selected = ui.selectedGrade == null,
                            onClick = { scope.launch { presenter.selectGrade(null) } },
                        )
                        ui.grades.forEach { grade ->
                            FilterChipButton(
                                label = "${grade}年",
                                selected = ui.selectedGrade == grade,
                                onClick = { scope.launch { presenter.selectGrade(grade) } },
                            )
                        }
                    }
                }
            }

            Spacer(modifier = Modifier.height(12.dp))
        }
    }
}

@Composable
private fun FilterChipButton(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Surface(
        shape = RoundedCornerShape(12.dp),
        color = if (selected) KamattaColors.PrimaryContainer else KamattaColors.Surface,
        border = BorderStroke(
            width = 1.dp,
            color = if (selected) KamattaColors.Primary else KamattaColors.Border,
        ),
        modifier = Modifier.clickable(onClick = onClick),
    ) {
        Text(
            text = label,
            fontSize = 13.sp,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
            color = if (selected) KamattaColors.OnPrimaryContainer else KamattaColors.TextPrimary,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
        )
    }
}
