using System;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using PaperProto.Windows.Models;
using PaperProto.Windows.Services;

namespace PaperProto.Windows.Views;

public partial class SourcePicker : Window
{
    private readonly WallpaperApi _api;
    private string? _selection;
    private bool _checking;

    public static string? Choose(WallpaperApi api, string? selection, bool rotation, MainWindow owner)
    {
        var picker = new SourcePicker(api, selection, rotation) { Owner = owner };
        return picker.ShowDialog() == true ? picker._selection : null;
    }

    private SourcePicker(WallpaperApi api, string? selection, bool rotation)
    {
        _api = api;
        _selection = selection;
        InitializeComponent();
        Title = rotation ? "轮换图库" : "混搭图库";
        Hint.Text = rotation ? "从所选图库中随机轮换，沿用清晰度设置。" : "多选后交错展示。具体主题使用 Wallhaven，切回「全部」恢复混搭。";
        Follow.Visibility = rotation ? Visibility.Visible : Visibility.Collapsed;
        Follow.IsChecked = rotation && selection == null;
        Loaded += OnFollowClick;
    }

    private async void OnFollowClick(object sender, RoutedEventArgs args)
    {
        bool follow = Follow.IsChecked == true;
        Custom.Visibility = follow ? Visibility.Collapsed : Visibility.Visible;
        UpdateState();
        if (!follow && Options.Children.Count == 0) await CheckAsync(false);
    }

    private async void OnRefresh(object sender, RoutedEventArgs args) => await CheckAsync(true);

    private async Task CheckAsync(bool force)
    {
        if (_checking) return;
        _checking = true;
        if (Options.Children.Count > 0) _selection = string.Join(",", CheckedIds());
        Options.Children.Clear();
        UpdateState();
        var available = await _api.CheckSourcesAsync(force);
        var selected = GalleryFilter.Selected(_selection ?? "all");
        foreach (var key in available)
        {
            var item = new CheckBox
            {
                Content = GalleryFilter.Sources[key], Tag = key, IsChecked = selected.Contains(key),
                FontSize = 14, Padding = new Thickness(8, 0, 0, 0), Margin = new Thickness(10, 9, 10, 9),
                VerticalContentAlignment = VerticalAlignment.Center,
            };
            item.SetResourceReference(ForegroundProperty, "TextPrimaryBrush");
            item.Click += (_, _) => UpdateState();
            Options.Children.Add(item);
        }
        _checking = false;
        UpdateState();
    }

    private string[] CheckedIds() => Options.Children.OfType<CheckBox>()
        .Where(item => item.IsChecked == true).Select(item => (string)item.Tag).ToArray();

    private void UpdateState()
    {
        int count = CheckedIds().Length;
        Refresh.IsEnabled = !_checking;
        Status.Text = _checking ? "正在检查图源…" : Options.Children.Count == 0 ? "暂无可用图库" : $"已选 {count} 个图库";
        Done.IsEnabled = Follow.IsChecked == true || (!_checking && count > 0);
    }

    private void OnDone(object sender, RoutedEventArgs args)
    {
        _selection = Follow.IsChecked == true ? "" : string.Join(",", CheckedIds());
        DialogResult = true;
    }
}
