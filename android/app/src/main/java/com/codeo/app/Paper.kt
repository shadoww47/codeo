package com.codeo.app

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.material3.AlertDialog as MAlertDialog
import androidx.compose.material3.Button as MButton
import androidx.compose.material3.OutlinedButton as MOutlinedButton
import androidx.compose.material3.OutlinedTextField as MOutlinedTextField
import androidx.compose.material3.Switch as MSwitch
import androidx.compose.material3.TextButton as MTextButton

/*
 * Paper components. Every screen calls these (same names as Material) so buttons, fields, dialogs and switches
 * look the same everywhere: flat, hairline borders, soft corners, no shadows, no tinted surfaces.
 */
private val PaperShape = RoundedCornerShape(14.dp)

@Composable
fun Button(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, shape: Shape = PaperShape,
    colors: ButtonColors = ButtonDefaults.buttonColors(), contentPadding: PaddingValues = ButtonDefaults.ContentPadding, content: @Composable RowScope.() -> Unit,
) = MButton(onClick, modifier, enabled, shape, colors, ButtonDefaults.buttonElevation(0.dp, 0.dp, 0.dp, 0.dp, 0.dp), null, contentPadding, content = content)

@Composable
fun OutlinedButton(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, shape: Shape = PaperShape,
    colors: ButtonColors = ButtonDefaults.outlinedButtonColors(), content: @Composable RowScope.() -> Unit,
) = MOutlinedButton(onClick, modifier, enabled, shape, colors, null, BorderStroke(1.dp, MaterialTheme.colorScheme.outline), content = content)

@Composable
fun TextButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) =
    MTextButton(onClick, modifier, enabled, RoundedCornerShape(12.dp), content = content)

@Composable
fun OutlinedTextField(
    value: String, onValueChange: (String) -> Unit, modifier: Modifier = Modifier, textStyle: TextStyle = TextStyle.Default,
    label: (@Composable () -> Unit)? = null, placeholder: (@Composable () -> Unit)? = null, leadingIcon: (@Composable () -> Unit)? = null,
    visualTransformation: VisualTransformation = VisualTransformation.None, keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    singleLine: Boolean = false, maxLines: Int = if (singleLine) 1 else Int.MAX_VALUE, minLines: Int = 1, shape: Shape = PaperShape,
) {
    val cs = MaterialTheme.colorScheme
    MOutlinedTextField(
        value = value, onValueChange = onValueChange, modifier = modifier, textStyle = textStyle, label = label, placeholder = placeholder, leadingIcon = leadingIcon,
        visualTransformation = visualTransformation, keyboardOptions = keyboardOptions, keyboardActions = KeyboardActions.Default, singleLine = singleLine, maxLines = maxLines, minLines = minLines, shape = shape,
        colors = OutlinedTextFieldDefaults.colors(
            focusedBorderColor = Accents.color, unfocusedBorderColor = cs.outline, cursorColor = Accents.color,
            focusedContainerColor = Color.Transparent, unfocusedContainerColor = Color.Transparent,
            focusedLabelColor = Accents.color, unfocusedLabelColor = cs.onSurfaceVariant,
            focusedPlaceholderColor = cs.onSurfaceVariant.copy(alpha = 0.7f), unfocusedPlaceholderColor = cs.onSurfaceVariant.copy(alpha = 0.7f),
        ),
    )
}

@Composable
fun AlertDialog(
    onDismissRequest: () -> Unit, confirmButton: @Composable () -> Unit, dismissButton: (@Composable () -> Unit)? = null,
    title: (@Composable () -> Unit)? = null, text: (@Composable () -> Unit)? = null,
) = MAlertDialog(
    onDismissRequest = onDismissRequest, confirmButton = confirmButton, dismissButton = dismissButton, title = title, text = text,
    shape = RoundedCornerShape(24.dp), containerColor = MaterialTheme.colorScheme.surface, tonalElevation = 0.dp,
)

@Composable
fun Switch(checked: Boolean, onCheckedChange: ((Boolean) -> Unit)?) {
    val cs = MaterialTheme.colorScheme
    MSwitch(
        checked, onCheckedChange,
        colors = SwitchDefaults.colors(
            checkedThumbColor = Color.White, checkedTrackColor = Accents.color, checkedBorderColor = Accents.color,
            uncheckedThumbColor = cs.onSurfaceVariant, uncheckedTrackColor = cs.surfaceVariant, uncheckedBorderColor = cs.outline,
        ),
    )
}
