using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using PaperProto.Windows.Models;

namespace PaperProto.Windows.Controls;

/// <summary>
/// 瀑布流面板：按可用宽度自动决定列数（约 220–300px 一列），
/// 每个条目按附加属性 AspectRatio（宽/高）算高度，并放进当前最矮的一列（对齐 iOS 版 Masonry.split 的思路）。
/// </summary>
public sealed class MasonryPanel : Panel
{
    public static readonly DependencyProperty SpacingProperty = DependencyProperty.Register(
        nameof(Spacing), typeof(double), typeof(MasonryPanel),
        new FrameworkPropertyMetadata(14.0, FrameworkPropertyMetadataOptions.AffectsMeasure));

    public static readonly DependencyProperty MinColumnWidthProperty = DependencyProperty.Register(
        nameof(MinColumnWidth), typeof(double), typeof(MasonryPanel),
        new FrameworkPropertyMetadata(220.0, FrameworkPropertyMetadataOptions.AffectsMeasure));

    public static readonly DependencyProperty MaxColumnsProperty = DependencyProperty.Register(
        nameof(MaxColumns), typeof(int), typeof(MasonryPanel),
        new FrameworkPropertyMetadata(6, FrameworkPropertyMetadataOptions.AffectsMeasure));

    public static readonly DependencyProperty AspectRatioProperty = DependencyProperty.RegisterAttached(
        "AspectRatio", typeof(double), typeof(MasonryPanel),
        new FrameworkPropertyMetadata(1.0, FrameworkPropertyMetadataOptions.AffectsParentMeasure));

    public static double GetAspectRatio(DependencyObject element) => (double)element.GetValue(AspectRatioProperty);
    public static void SetAspectRatio(DependencyObject element, double value) => element.SetValue(AspectRatioProperty, value);

    public double Spacing
    {
        get => (double)GetValue(SpacingProperty);
        set => SetValue(SpacingProperty, value);
    }

    public double MinColumnWidth
    {
        get => (double)GetValue(MinColumnWidthProperty);
        set => SetValue(MinColumnWidthProperty, value);
    }

    public int MaxColumns
    {
        get => (int)GetValue(MaxColumnsProperty);
        set => SetValue(MaxColumnsProperty, value);
    }

    private readonly List<Rect> _rects = new();

    protected override Size MeasureOverride(Size availableSize)
    {
        _rects.Clear();
        int count = InternalChildren.Count;
        double width = double.IsInfinity(availableSize.Width) || availableSize.Width <= 0 ? 900 : availableSize.Width;
        if (count == 0) return new Size(width, 0);

        double spacing = Math.Max(0, Spacing);
        // 整页为超宽图时减少列数，给 32:9 卡片的预览和操作按钮留足高度。
        bool panoramic = InternalChildren.Cast<UIElement>().All(child => GetAspectRatio(child) >= PaperPhoto.UltraWideRatio);
        double minimum = Math.Max(panoramic ? 390 : 80, MinColumnWidth);
        int columns = (int)((width + spacing) / (minimum + spacing));
        columns = Math.Clamp(columns, 1, Math.Max(1, Math.Min(MaxColumns, count)));
        double columnWidth = (width - spacing * (columns - 1)) / columns;

        var heights = new double[columns];
        for (int i = 0; i < count; i++)
        {
            var child = InternalChildren[i];
            double aspect = GetAspectRatio(child);
            if (double.IsNaN(aspect) || aspect <= 0) aspect = 1;
            aspect = Math.Clamp(aspect, 0.45, 3.6);

            // 放进当前最矮的一列（相同时取靠左的列）
            int target = 0;
            for (int c = 1; c < columns; c++)
            {
                if (heights[c] < heights[target] - 0.01) target = c;
            }

            double x = target * (columnWidth + spacing);
            double y = heights[target];
            double height = Math.Max(96, Math.Round(columnWidth / aspect));
            var rect = new Rect(x, y, columnWidth, height);
            _rects.Add(rect);
            child.Measure(new Size(columnWidth, height));
            heights[target] = y + height + spacing;
        }

        double total = heights.Max() - spacing;
        return new Size(width, Math.Max(0, total));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        int count = Math.Min(InternalChildren.Count, _rects.Count);
        for (int i = 0; i < count; i++)
        {
            InternalChildren[i].Arrange(_rects[i]);
        }
        return finalSize;
    }
}
