defmodule Shop.Orders do
  @moduledoc """
  Orders and what is in them.

  # Notes

  Every line here is level with the quotes.
  """

  use Shop.Context,
    repo: Shop.Repo,
    schemas: [Order, Item]

  import Ecto.Query, only: [from: 2]

  alias Shop.{
    Item,
    Order
  }

  @type t :: %__MODULE__{
          id: integer(),
          state: :open | :paid
        }

  @type state ::
          :open
          | :paid
          | :shipped

  @states [
    :open,
    :paid,
    # Not used yet.
    :shipped
  ]

  defstruct id: nil,
            state: :open,
            items: %{
              list: [],
              count: 0
            }

  @spec total(t(), keyword()) ::
          {:ok, integer()}
          | {:error, term()}
  def total(order, opts \\ [])

  def total(%Order{items: []}, _opts), do: {:ok, 0}

  def total(%Order{} = order, opts)
      when is_list(opts) and
             opts != [] do
    # The sum comes first.
    sum =
      order.items
      |> Enum.reject(& &1.free?)
      |> Enum.map(fn item ->
        price = item.price
        price * item.count
      end)
      |> Enum.sum()

    case Keyword.fetch(opts, :discount) do
      {:ok, discount} when discount > sum ->
        {:error, :discount}

      # A smaller one is taken off.
      {:ok, discount} ->
        {:ok, sum - discount}

      :error ->
        {:ok, sum}
    end
  end

  def pay(order, card) do
    with {:ok, sum} <- total(order),
         {:ok, charge} <-
           Shop.Bank.charge(card, sum),
         :ok <- log(charge) do
      {:ok, %{order | state: :paid}}
    else
      {:error, :declined} ->
        {:error, "declined"}

      error ->
        error
    end
  end

  defp log(charge) do
    if charge.sum > 1000 and
         charge.new? do
      Logger.info("large")
    else
      Logger.debug(
        "charge " <>
          inspect(charge),
        sum: charge.sum
      )
    end

    :ok
  rescue
    e in RuntimeError ->
      {:error, e}
  catch
    :exit, reason -> {:error, reason}
  after
    Logger.flush()
  end

  def ship(order) do
    end_time = DateTime.utc_now()

    receive do
      {:shipped, ^order} ->
        :ok
    after
      5_000 ->
        cond do
          end_time == nil -> :never
          true -> :late
        end
    end

    note = [
      if: 1,
      else: 2
    ]

    changes = %{
      order
      | state: :shipped,
        items: []
    }

    for item <- order.items,
        item.count > 0,
        do: item

    Enum.each(order.items, fn
      %{free?: true} -> :ok
      item -> send(self(), {:ship, item})
    end)

    {:noreply,
     order
     |> Map.merge(changes)
     |> Map.put(:else, end_time)}
  end

  def render(assigns) do
    ~H"""
    <div id="order">
      <p class={[
        "state",
        @paid && "paid"
      ]}>
        {gettext(
          "Order"
        )}
      </p>
      <%= for item <- @items do %>
        <.item item={item} />
      <% end %>
    </div>
    """
  end

  test "totals" do
    assert capture_log(fn ->
             total(%Order{})
           end) =~ "total"

    assert total(%Order{items: [1]}) ==
             {:ok, 1}

    assert_raise ArgumentError, fn ->
      total(nil)
    end
  end
end
