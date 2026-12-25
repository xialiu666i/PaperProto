using System;
using System.Collections.Specialized;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using PaperProto.Windows.Models;
using PaperProto.Windows.Services;
using PaperProto.Windows.ViewModels;

namespace PaperProto.Windows.Controls;

/// <summary>由 Rust 从条目比例计算整页高度，WPF 只实例化当前视口和预取区的卡片。</summary>
public sealed class MasonryPanel : VirtualizingPanel
{
    private ScrollViewer? _scroller;
    private GalleryCore.LayoutCell[] _cells = Array.Empty<GalleryCore.LayoutCell>();
    private int _first;
    private int _end;
    private double _layoutWidth = -1;
    private double _extent;

    public MasonryPanel()
    {
        Loaded += (_, _) =>
        {
            for (var node = VisualTreeHelper.GetParent(this); node != null; node = VisualTreeHelper.GetParent(node))
            {
                if (node is not ScrollViewer scroller) continue;
                _scroller = scroller;
                scroller.ScrollChanged += OnScroll;
                break;
            }
            InvalidateMeasure();
        };
        Unloaded += (_, _) =>
        {
            if (_scroller != null) _scroller.ScrollChanged -= OnScroll;
            _scroller = null;
        };
    }

    private void OnScroll(object sender, ScrollChangedEventArgs e)
    {
        if (e.VerticalChange == 0 && e.ViewportHeightChange == 0) return;
        // ScrollViewer 已负责像素位移，预取区没有跨过卡片边界时跳过整轮测量。
        var view = GalleryCore.VisibleRange(_cells, _cells.Length, e.VerticalOffset, e.ViewportHeight);
        if (view.First != _first || view.End != _end) InvalidateMeasure();
    }

    protected override void OnItemsChanged(object sender, ItemsChangedEventArgs args)
    {
        base.OnItemsChanged(sender, args);
        _layoutWidth = -1;
        _cells = Array.Empty<GalleryCore.LayoutCell>();
        // 追加翻页保留已显示的容器。移除或移动时，生成器已经更新了索引，需同步移除对应视觉元素。
        if (args.ItemUICount > 0 && args.Action is NotifyCollectionChangedAction.Remove
            or NotifyCollectionChangedAction.Replace or NotifyCollectionChangedAction.Move)
        {
            int start = args.Action == NotifyCollectionChangedAction.Move ? args.OldPosition.Index : args.Position.Index;
            RemoveInternalChildRange(start, args.ItemUICount);
        }
    }

    protected override Size MeasureOverride(Size availableSize)
    {
        var items = ItemsControl.GetItemsOwner(this).Items;
        double width = double.IsFinite(availableSize.Width) ? availableSize.Width : 900;
        if (_cells.Length != items.Count)
        {
            _layoutWidth = -1;
            _cells = new GalleryCore.LayoutCell[items.Count];
            for (int i = 0; i < items.Count; i++)
                _cells[i].Aspect = ((PhotoItem)items[i]).GridAspectRatio;
        }

        if (_layoutWidth != width)
        {
            _extent = GalleryCore.Layout(_cells, _cells.Length, width, PaperPhoto.UltraWideRatio);
            _layoutWidth = width;
        }
        var view = GalleryCore.VisibleRange(_cells, _cells.Length, _scroller?.VerticalOffset ?? 0,
            _scroller?.ViewportHeight ?? 0);
        _first = view.First;
        _end = view.End;

        // 先释放滑出预取区的容器，再按原列表顺序生成缺失项，保留相邻视口重叠的卡片。
        var children = InternalChildren;
        var generator = (IRecyclingItemContainerGenerator)ItemContainerGenerator;
        for (int i = children.Count - 1; i >= 0; i--)
        {
            var position = new GeneratorPosition(i, 0);
            int index = generator.IndexFromGeneratorPosition(position);
            if (index >= view.First && index < view.End) continue;
            // WPF 虚拟化会先把 DataContext 换成 DisconnectedSource，此后卡片收不到原条目的隐藏事件。
            // 必须在移除容器前清掉列表模型持有的位图，并取消排队中的下载。
            ((PhotoItem)items[index]).ReleaseThumb();
            generator.Recycle(position, 1);
            RemoveInternalChildRange(i, 1);
        }
        if (view.End > view.First)
        {
            var start = generator.GeneratorPositionFromIndex(view.First);
            using var generation = generator.StartAt(start, GeneratorDirection.Forward, true);
            for (int i = view.First; i < view.End; i++)
            {
                var child = (UIElement)generator.GenerateNext(out _);
                int slot = i - view.First;
                // GenerateNext 对复用和已在树中的容器都返回“非新建”，按实际子项判断是否需要挂回。
                if (slot >= children.Count || !ReferenceEquals(children[slot], child))
                {
                    InsertInternalChild(slot, child);
                    generator.PrepareItemContainer(child);
                }
                child.Measure(new Size(_cells[i].Width, _cells[i].Height));
            }
        }
        return new Size(width, _extent);
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        for (int i = 0; i < InternalChildren.Count; i++)
        {
            var cell = _cells[_first + i];
            InternalChildren[i].Arrange(new Rect(cell.X, cell.Y, cell.Width, cell.Height));
        }
        return finalSize;
    }
}
